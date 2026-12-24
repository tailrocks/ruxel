# How Ruxel works

This page explains what happens between `ruxel apply` and a changed server, and why it is built this way.
[Architecture](ARCHITECTURE.md) and [Execution model](design/execution-model.md) give the details for contributors.

## Two programs

`ruxel` runs on your machine. It evaluates the workflow, connects to the servers, and decides which step runs next.
`ruxel-agent` runs on each server. It looks at the server, changes it, and answers.

The agent is one file. It needs no Python, and [the portable build](building-libblkid.md) needs no shared libraries. For its work it calls the programs of the server, such as `apt-get` and `systemctl`. It starts at the beginning of a run and ends with it. It opens no network port, because the two programs talk through the SSH connection.

## A run

1. `ruxel` evaluates the Pkl file and checks the result. A mistake ends the run here.
2. It turns each step into operations of the engine. An `AptRepository` step, for example, becomes one operation for the key and one for the source file. The first one of a stage also makes the directory for the keys.
3. It asks `ssh -G` where the connection would go. It refuses a DNS name and a jump host, and then connects to exactly the address that it checked.
4. It looks for the agent on the server under the hash of its content, and copies it when it is missing.
5. It sends the operations of the first stage. Hosts work at the same time, and each host runs its own steps in order.
6. At the end of the stage each host restarts or reloads the services that need it.
7. The next stage starts when all hosts have finished.

`plan` ends after the second point. `check` and `diff` go through all points, but the agent only compares. The exception is `Capture`: its script runs in `check` and `diff` too, because later steps need the output. A script that changes the server changes it there as well, so a `Capture` must only read.

The messages between the programs are [Protocol Buffers](https://protobuf.dev). Both sides must have the same protocol version, so `ruxel` refuses an agent with another protocol version. Build both programs from the same commit.

## Why a second run changes nothing

Each step describes a state. The agent reads the present state first and acts only on a difference.
A `File` compares content, mode, and owner. `AptPackages` asks the package database.

A program has no state that Ruxel can see. You say with `creates`, `onChangeOf`, and `changes` when it runs and what it reports.

After a successful step, the agent can store the result together with facts about the thing, such as the hash of a file or the version of a package. On the next run it checks these facts and skips the step when all of them hold.
It stores nothing for a step that receives a secret. After the first such step, it skips no step on that server any more, and the same holds for every other server that runs a later step of this run.
[Idempotency and verification](design/idempotency-and-verification.md) has the exact rules.

## What makes it fast

- One agent process serves a host for the whole run. No program is copied and started for each step.
- `ruxel` connects to the hosts at the same time, and up to `--jobs` hosts work at the same time.
- Hosts do not wait for each other after each step, only at the end of a stage. The first step with a secret in a run is an exception: it waits for the steps that run on other hosts, and new steps wait for it.
- A step whose stored result still holds needs only the check of its facts. This does not apply to a server that has received a secret.
- The agent stays on the server, so a later run does not copy it again.
- The workflow is evaluated once, before the run.

The start is slower than it could be. `ruxel` logs in with `ssh` more than ten times on each host before the agent starts, to check the directories and the file of the agent. A server with a slow login makes each run longer.

This page gives no numbers, because the project has no published measurement. In most runs the programs that a step starts, such as `apt-get`, take most of the time, and Ruxel does not make them faster.

## What it refuses

Ruxel stops instead of guessing in these cases:

- The host key has changed, or it is unknown and you did not give `--accept-new-host-key`.
- Two steps of a stage give one thing two different states.
- A disk already has a signature, or a device already has another filesystem.
- A path to delete is a system directory.
- A file with a secret would be readable by other accounts.
- An account to remove is `root` or a system account, or has another `uid` than the one that you gave.

You can also build a `ruxel` that refuses certain addresses. Write one address or network on each line of a file, and set `RUXEL_GUARD_DENY_FILE` to its path during the build. `ruxel --version` prints the number of entries.

## Secrets

`ruxel` reads a secret from its store when a step needs it, during `apply`, and sends it to the agent for that step.
The output hides the value. For a changed file, it shows a short fingerprint.
[Secrets in output and state](secret-provenance.md) states what is protected and what is not.
