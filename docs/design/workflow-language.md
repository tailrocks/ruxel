# Workflow language

The workflow language is the Pkl layer an author writes. It sits above the
engine schema (`Config`, `Play`, `Task` in `schema/ruxel/engine/Engine.pkl`).
`Workflow.pkl` lowers every `Stage` to a `Play` and every step to one or more
`Task` values through `schema/ruxel/internal/Lowering.pkl`, so the controller
and agent never see the workflow types. This page records the principles of
the language, when a command runs, how steps are identified, and what
evaluation rejects. It does not describe run-time behavior; see
[execution model](execution-model.md).

## Shape

A workflow amends `modulepath:/ruxel/Workflow.pkl`, sets `name`, and lists
`stages`. A stage has a `title`, a list of `hosts` and a list of `steps`.

```pkl
amends "modulepath:/ruxel/Workflow.pkl"

import "modulepath:/ruxel/Linux.pkl" as linux
import "inventory.pkl"

name = "users"

stages {
  new Stage {
    title = "Accounts"
    hosts = inventory.all
    steps {
      new linux.Group { name = "deploy"; gid = 2000 }
      new linux.User {
        user = "deploy"
        uid = 2000
        group = "deploy"
        groups = new Listing { "adm" }
        shell = "/bin/bash"
        home = "/home/deploy"
      }
    }
  }
}
```

`inventory.pkl` is an ordinary module that extends `Core.pkl` and defines
`Host` values with a `name` and an `address`.

`name` must not be empty. The agent keeps its result ledger per workflow name,
so two workflows with one name would share ledger records (see
[idempotency and verification](idempotency-and-verification.md)).

## Principles

1. **A workflow reads top to bottom.** Stages run one after another. In a
   stage, each host runs the steps in the order written. The next stage starts
   when the stage has finished on all of its hosts.
2. **A step says how a thing should be.** `File`, `Directory`, `Service` and
   the other classes describe a target state with typed, defaulted fields.
   A step is not a function call that happens to change something.
3. **Pkl is the only language.** Values known before the run are computed in
   Pkl. The few run-time facts each have one named field: whether a step
   changed (`onChangeOf`), whether a path exists (`creates`), what a script
   printed (`Capture.stdout()`), and the current host (`currentHost`). The
   language has no `when` field, no `Assert` step and no expression objects.
   Lowering emits the engine's `when` for the `creates` and `onChangeOf`
   guards.
4. **A reference between steps is checked at evaluation.** A step that reacts
   to another names the step as an object, not a string. Evaluation fails if
   the target is not an earlier step of the same stage with exactly the same
   settings.
5. **Reuse is a class.** A `Recipe` is a class with typed parameters and a
   `steps()` method. A recipe has no title and no change of its own.
6. **One way to do each thing.** A program runs with `Command`, a Bash script
   with `Script`, a read-only script with `Capture`. A service takes restart
   triggers or reload triggers, never both.
7. **One name has one meaning.** `title` is the step's line in the plan.
   `name` is the name of the managed thing: a service, a package repository,
   a timezone.

## Kinds of text

Every text field is `Static` unless its documentation says otherwise. A
`Static` string is known before the run and contains no NUL. Two other kinds
carry reserved prefixes that `Static` rejects:

- A run-time value (`currentHost`, `Capture.stdout()`) is allowed only in the
  sinks that accept it: `File.content`, `Mount.src` (for example a captured
  device UUID), `Notice.message` and `PendingRestartNotice.output`. It is
  filled in on the host.
- A secret (`core.fnox(...)`, `core.onePassword(...)`) is allowed in
  `File.content` and in the `environment` of a `Command` or `Script`. The
  controller resolves it at apply time. A secret is a `SecretText`, not a
  `String`, so it cannot be trimmed, compared or placed in a path.

Call the secret functions through an import of Core
(`import "modulepath:/ruxel/Core.pkl" as core`), not through the workflow's own
module. See [Pkl authoring and pklr](pkl-authoring-and-pklr.md).

## When a command runs

Ruxel cannot see what a program does, so `Command`, `Script` and
`FetchedScript` say when they run:

| Fields set | The step runs when |
|---|---|
| neither | every apply |
| `creates` | the path does not exist |
| `onChangeOf` | a listed step changed earlier in the stage |
| both | the path does not exist, or a listed step changed |

`changes` sets only what a run reports: `"always"` (default), `"never"`, or
`UnlessOutput` (a change unless the output contains the given text). It never
decides whether the program runs. A step that never reports a change cannot
appear in `onChangeOf`, `restartOnChangeOf` or `reloadOnChangeOf`, and a
recipe cannot appear there either: list the recipe's steps that matter.

## Step identity and repeats

Two steps are the same step only when every setting matches. For steps that
run again where they are written, identity includes the plan line (the
`title`, or the generated description).

| An exact repeat in one stage of | Result |
|---|---|
| `File`, `Directory`, `Symlink`, and other steps that manage a thing | The same step. It runs once, where it first appears. |
| `Command`, `Script`, `AptPackages`, `AptPackageIndex`, `Service` | Runs again where written, with its own result, because order matters. |
| `Capture` | Rejected. A capture runs once per stage. |

Two steps that manage the same thing with different settings conflict. The
rule is that a stage declares one state for each thing, so the second state
belongs in a later stage. A reference to a step that runs more than once means
every earlier run: the reaction fires when any of them changed.

A recipe used twice in a stage adds its steps twice. A recipe that needs a
capture shared between uses takes the capture as a parameter and reads
`stdout()` without listing it. An optional parameter
(`sharedCaHash: Capture? = null`) lets the recipe read the value itself when
nobody shares it.

## What evaluation rejects

Each case below has a file under `tests/workflow/invalid/`. The workflow tests
in `crates/ruxel-config/tests/workflow.rs` evaluate each file and require the
message on its `// expect:` line. `ruxel plan`, `check`, `diff` and `apply`
print only a generic evaluation error, because Pkl messages can quote
configuration values. Use `ruxel config dump <file>` to read the message.

| Mistake | Test file |
|---|---|
| Reacting to a step that is not in the stage, comes later, or has other settings | `missing-dependency.pkl`, `later-dependency.pkl` |
| Reacting to a recipe | `recipe-dependency.pkl` |
| Reacting to a step that never reports a change | the `never reports a change` message in `Lowering.pkl` |
| Using `stdout()` of a capture that is listed later or not at all | `capture-listed-later.pkl`, `capture-not-in-stage.pkl` |
| Listing a capture twice | `capture-listed-twice.pkl`, `recipe-capture-used-twice.pkl` |
| Two different states for one thing in a stage | `conflict-inside-recipe.pkl`, `conflict-in-nested-recipe.pkl` |
| A title on a recipe | `recipe-title.pkl` |
| A host listed twice in a stage | `duplicate-stage-host.pkl` |
| Restart triggers on a stopped service | `restart-stopped-service.pkl` |
| Restart and reload triggers on one service | the `restart triggers or reload triggers, not both` message in `Lowering.pkl` |
| A run-time value or secret in a `Static` field | a type error on `Static`, `StaticList` or `Arguments` |

Rules that compare several fields are sentences thrown by `Lowering.pkl`, not
type constraints: a violated constraint prints its source text, and a sentence
says what to change.

## Module layers

The binary serves these modules under `modulepath:/ruxel/`:

| Module | Content |
|---|---|
| `Core.pkl` | The workflow shape (`Stage`, `Host`, `Recipe`, `Step`), the secret functions, and steps tied to no system: `File`, `Directory`, `Symlink`, `Absent`, `EnsureLine`, `ReplaceLine`, `Command`, `Script`, `Capture`, `FetchedScript`, `FetchSecret`, `Notice` |
| `Workflow.pkl` | Extends `Core.pkl`. Workflow files amend it. |
| `Linux.pkl` | `Timezone`, `Sysctl`, `User`, `Group`, `GitCheckout`, `GitBranch`, `IptablesRule` |
| `Systemd.pkl` | `Service`, `SystemdTimer` |
| `Debian.pkl` | `AptPackageIndex`, `AptPackages`, `AptSystemUpgrade`, `AptPreference`, `DebconfEntry`, `AptRepository` |
| `Storage.pkl` | `VolumeGroup`, `LogicalVolume`, `Filesystem`, `Mount` |
| `Postgres.pkl` | `Role`, `Database`, `Schema`, `Privilege`, `PgHbaFile`, `PendingRestartNotice` |
| `engine/Engine.pkl` | The engine schema |
| `internal/Lowering.pkl` | The lowering. Authors never read or import it. |

A recipe or inventory file extends `modulepath:/ruxel/Core.pkl` and imports
each layer module it uses under a qualified name, such as
`import "modulepath:/ruxel/Systemd.pkl" as systemd`, then writes
`new systemd.Service { ... }`. Layer step classes extend `core.Step`. The binary rejects a configuration
built from a copy of any of these modules.

Layer modules repeat the Core typealiases they use. Pklr drops the
constraints of a typealias reached through a dotted import, so each layer holds
a local copy, and `crates/ruxel-config/tests/schema_layers.rs` pins each copy
to the text in Core.
