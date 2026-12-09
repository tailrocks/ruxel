# Idempotency and verification

This page states the contract every capability must meet, the guards that
make commands repeatable, how the agent's result ledger works, and the
checklist for calling a capability verified. Pre-1.0 status applies: the
schema is an interface, not evidence of verification.

## The converged-run contract

After a successful `apply`, a second `apply` against the same hosts changes
nothing, and `check` reports no pending change.

- `apply` reports `changed` only for tasks that changed the host.
- `check` and `diff` connect to the hosts and request non-mutating checks.
- With `--detailed-exitcode`, `ruxel` exits `3` when a run reports changes
  and `0` when it reports none. A converged host therefore gives exit `0` for
  `check --detailed-exitcode`. The exit logic is in
  `crates/ruxel/src/commands/run.rs`.
- `plan` never connects, so it cannot show convergence. With
  `--detailed-exitcode` it exits `3` whenever it selects any operation.

A step that reports a change on every run breaks the contract. The author must
either guard it or state `changes = "never"` when the program only refreshes or
inspects.

## Command guards

The workflow language has two guards for a `Command`, `Script` or
`FetchedScript`, and one report rule. See
[workflow language](workflow-language.md) for the table of when a step runs.

| Field | Meaning | What the run reports |
|---|---|---|
| `creates` | Skip the command when the path exists. | Skipped, `changed = false`, cause `creates_exists`. |
| `onChangeOf` | Run when a listed earlier step changed. | The command's own `changes` rule. |
| `changes` | What a successful run reports: `"always"`, `"never"`, or `UnlessOutput`. | A change, none, or a change unless the output contains the text. |

How `creates` behaves, from `crates/ruxel-agent/src/modules/command.rs` and
`crates/ruxel-engine/src/controller/tests/creates_environment.rs`:

- The controller probes the path before it resolves the task's environment, so
  a skipped task reads no secret store.
- The agent checks the path again immediately before the command runs. The
  controller's answer can be stale. If the path appeared, the command does not
  run and nothing is reported as changed. If it vanished, the command runs.
- When a watched step changed (`onChangeOf`), the command runs even if the
  path exists.
- In `check` and `diff`, a command with `creates` and a missing path reports a
  pending change. A workflow `Command` or `Script` without `creates` also
  reports a pending change under the default `changes = "always"`: lowering
  attaches the change rule and counts the agent's check-mode `skipped` result
  as changed. Only `changes = "never"` or a `creates` marker lets such a step
  read as converged.
- `creates` is not supported together with `become_user`.

The language has no `removes`, `unless` or `onlyIf` field. A guard on live
state other than a path has no spelling in the language. State the change
rule with `changes`, or give the path a `creates` marker.

## The result ledger

The agent caches the result of a task so that a later run can skip work
whose effect still holds. It keeps records per workflow name, in its state
directory, and a session reads, writes and prunes only its own workflow's
records. Source: `crates/ruxel-agent/src/ledger.rs`.

**Key.** The controller computes the key in
`crates/ruxel-engine/src/controller/ledger.rs`. It is a BLAKE3 hash, 64 hex
characters, over canonical JSON of: the key version, the module, the task
name, the rendered parameters, the free-form argument, the become user, the
environment, and a hash of any source bytes. Reordering map keys does not
change it. A different parameter, environment value or source byte does.

**Serving a record.** The agent serves a cached result only if every probe
recorded with it still holds. The probes check file content, mode and owner,
directory attributes, package versions, unit state, and sysctl values. The
agent does not use the ledger in check mode, with `become_user`, or for a task
the cache does not allow (`cache_allowed`). Tasks that are never cached
include `apt` with `update_cache`, `upgrade`, `autoremove`, `hold` or
`state = "latest"`, `systemd` with `daemon_reload` or a `restarted` or
`reloaded` state, recursive `file`, and every module not on the allow list.

**Secrets and the key.** A task that receives a secret, and a task marked
`noLog`, gets an empty key. An empty key means the agent records no result
and serves none, so such a task runs on every apply. This is how a rotated
secret takes effect: no stale record can exist for it, and the key never
carries a value or a hash of one. A hash of a short secret would let anyone
who reads the ledger test guesses. The test
`no_log_never_produces_a_key` in the ledger tests pins the empty key.

## Sensitive results

A task that receives a secret or runs under a secret-dependent condition
suppresses its result payload. Plans and diffs show a fingerprint instead of
text: the first eight hex characters of a BLAKE3 hash keyed with a random key
drawn once per process (`crates/ruxel-engine/src/secrets/fingerprint.rs`). The
fingerprint compares only within one run and is not an offline guessing aid.
`File` content that holds a secret requires mode `0600` or narrower.

Before the agent executes a sensitive request it creates a private empty
`sensitive-effects` marker in its state directory. A later run that sees the
marker censors results and metadata. See
[secret provenance](../secret-provenance.md) for scope and limits.

## Checklist for calling a capability verified

A capability is not verified until every item holds. Say which items you ran
when you report it.

1. **Unit tests.** The agent module, the controller logic and the schema
   constraints each have tests for success and for every refusal path.
2. **Golden workflows.** A valid and an invalid workflow under
   `tests/workflow/` lower as expected. Under `crates/ruxel-config`, the
   `dual_evaluator` tests evaluate the listed examples with pklr and with the
   official `pkl` CLI and compare the results (`mise run dual-evaluator`).
3. **Local acceptance.** `mise run acceptance-local` runs the synthetic
   suite against real local agent processes on disposable paths.
4. **A run on a fresh VM.** Apply the workflow to a new disposable machine
   authorized for the test. See [operator setup](../OPERATOR-SETUP.md).
5. **A second run with zero changes.** Apply again, then run
   `check --detailed-exitcode`. The recap shows no changed task and the exit
   code is `0`.
6. **A verify workflow.** A read-only workflow made of `Capture` steps that
   fail the stage when the host differs from the intended state. A capture
   runs with `set -euo pipefail` and must not change the host.
7. **Drift and repair.** Change the managed thing by hand. `check
   --detailed-exitcode` exits `3`. `apply` repairs it. A new `check` exits
   `0`.
8. **Capability cases.** Test each case the capability itself defines,
   especially refusals that must leave the host unchanged. A step that needs a
   confirmation and does not receive it must roll back or not start, and the
   test shows the host state before and after.

Items 1 to 3 run in the repository. Items 4 to 8 are operator procedures that
need disposable targets. Passing a subset does not prove a provider or
platform complete.
