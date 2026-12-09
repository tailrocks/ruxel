# Execution model

This page describes what `crates/ruxel-engine` and `crates/ruxel-agent` do
today. A behavior that is not built is marked **planned** and is not a promise.
The workflow language lowers to the engine schema, so a stage is a `Play` and a
step is one or more `Task` values (see [workflow language](workflow-language.md)).

## Connection and protocol

1. The controller selects hosts with `--hosts` and tasks with `--tags`.
2. For `check`, `diff` and `apply`, it connects to every selected host and
   gathers facts before the first play. A host that fails to connect is
   recorded as failed and skipped by every play.
3. Each connection runs the agent over SSH. Controller and agent speak protocol
   version 4 (`PROTO_VERSION` in `crates/ruxel-proto/src/lib.rs`). A peer with
   another version fails the handshake. The handshake times out after 30
   seconds. A frame is at most 64 MiB.
4. `plan` never connects to a host and resolves no runtime values.

## Order and barriers

- Plays run one after another, in the order written. Stages are plays, so the
  next stage starts only after the current one has finished on all of its
  hosts.
- Within a play, hosts run concurrently, at most `--jobs` at a time (default 8,
  range 1 to 128).
- Within one host, the order is: `preTasks`, `tasks`, then handlers. Tasks run
  in the order written.
- A host whose recap shows a failure takes no part in later plays. Its session
  is marked aborted, and the shutdown does not prune the ledger records of
  tasks it never sent.
- A task that fails stops the host's play unless `ignoreErrors` is set or the
  task sits in a `block` with a `rescue`. Workflow-language steps do not set
  these fields.

Source: `crates/ruxel-engine/src/runtime/scheduler.rs` and
`crates/ruxel-engine/src/controller/run.rs`.

## Outputs between hosts and steps

- A task can `register` a result under a name. Later tasks of the same host
  read it as `results.<name>`. A workflow `Capture` lowers to a registered
  task, and `Capture.stdout()` lowers to a reference to that result.
- `Capture.runOn` lowers to `delegateTo` with a one-host `delegateAllow` list.
  The script runs on the named host, and the stage's hosts read the result.
  `FetchSecret` delegates the same way.
- `set_fact` values persist per host across plays.
- A value read at run time can appear only in the sinks that accept it
  (`File.content`, `Mount.src`, `Notice.message`,
  `PendingRestartNotice.output`). See the kinds of text in
  [workflow language](workflow-language.md).
- A secret travels from the controller's store to the agent only at apply
  time. `plan`, `check` and `diff` resolve lookups in synthetic mode.

## Waits and retries

- A task with `until` repeats up to `retries + 1` times, sleeping
  `delaySeconds` (default 5) between attempts. If the last attempt does not
  satisfy `until`, the task fails. Without `until`, `retries` has no effect.
  A workflow `Capture` with `retry { attempts = n }` lowers to
  `retries = n - 1`, `delaySeconds` from `retry.delay`, and an `until` that
  waits for exit status 0. Only `Capture` has a retry field. A capture also
  runs in `check` and `diff`, because later steps need its output.
- `Pause` waits for a number of seconds or minutes, or for a key press on a
  terminal. Without a terminal an interactive pause fails. The workflow
  language has no pause step.
- A readiness probe type (`WaitFor`) is **planned**. See
  [blocks and non-goals](blocks-and-non-goals.md).

## Handlers and triggers

- A task that reports a change and did not fail queues the handlers named in
  its `notify`.
- Handlers run once each, after all tasks of the host's play, in definition
  order. A handler can queue another, and the flush repeats until none is
  pending.
- A notified name with no handler is an error.
- A workflow `Service` with `restartOnChangeOf` or `reloadOnChangeOf` lowers to
  `notify` on the watched steps and one restart or reload handler for the
  service. Each service gets one handler however many steps ask for it.
- A command's `onChangeOf` lowers to `register` on the watched tasks and a
  `when` condition. See [idempotency and verification](idempotency-and-verification.md)
  for what each guard reports.

## Reboots

There is no reboot step, no wait for a host to return, and no reconnect logic
after a reboot. A workflow that reboots a host must end the play, and a later
run starts a new connection. A reboot step with a wait for the host is
**planned**.

## Interrupts and timeouts

- The agent keeps the default action for `SIGTERM` and `SIGINT`, including
  during a blocked task. A ledger record committed before the signal survives
  it, and a new session can connect afterwards
  (`crates/ruxel-agent/tests/protocol/signals.rs`).
- Killing the agent or losing the connection does not prove that a child
  process, such as a filesystem resize helper, has stopped. Establish that no
  helper runs before another mutation (see [operator setup](../OPERATOR-SETUP.md)).
- The controller sets no signal handler of its own. `ExitCode::Interrupted`
  (130) is defined in `crates/ruxel/src/exit.rs`, and no code path returns it.
  Handling `SIGINT` in the controller is **planned**.
- Timeouts that exist: an SSH connect timeout of 15 seconds, an admission probe
  timeout of 15 seconds, the 30-second handshake timeout, and a 10-second limit
  on the agent's account lookups. No task has a timeout field, so a command
  that does not return blocks its host. A per-step timeout is **planned**.

## Exit codes

`0` success, `1` internal error, `2` usage, `3` changes (with
`--detailed-exitcode`), `4` invalid configuration, `5` guard refused, `6`
secrets, `7` unreachable host, `8` failed task. An unreachable host takes
precedence over a failed task, and a failed task over changes. The table is in
`crates/ruxel/src/exit.rs` and `crates/ruxel/src/commands/run.rs`.
