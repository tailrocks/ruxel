# Join readiness

This page is the design of a step that joins a node to a Kubernetes cluster
and fails closed: the step writes its configuration and runs the join only
after a readiness gate has passed. The page is a design. `main` holds the gate
and the configuration file as a test recipe and holds no join.

## What exists on main

`tests/workflow/recipes/kubeadm-join.pkl` defines two things:

- `readCaHash`, a `Capture` that runs on a control plane, checks the API server
  and prints the hash of the cluster CA public key.
- `KubeadmJoinConfig`, a recipe that lists the capture, creates a mode `0700`
  directory and writes `join.yaml` with mode `0600`. The bootstrap token and
  the certificate key are the placeholders `@BOOTSTRAP_TOKEN@` and
  `@CERT_KEY@`. The recipe has no step that runs the join.

The recipe is an example the workflow tests evaluate. No workflow uses it to
join a node.

## The gate

The gate is one `Capture` with `runOn` set to a control plane that is already
running.

1. The script calls the API server's `/readyz` endpoint with a request timeout.
   A script runs under `set -euo pipefail`, so a failed call ends it.
2. The script computes the SHA-256 hash of the DER-encoded public key of the
   CA certificate and prints `sha256:` and 64 hexadecimal digits.
3. The script checks that shape itself and exits non-zero on a mismatch. The
   language has no assertion step, so the check belongs in the script.
4. `retry { attempts = 13 }` repeats the capture until the script exits with
   status 0. The default delay is five seconds.

`Retry.attempts` counts runs. `Lowering.pkl` turns 13 attempts into 12 retries.
The example recipe uses 12 attempts. Change it to 13 when the design is wired.

The limit is on attempts, not on elapsed time. A hung call is bounded only by
the request timeout, so the worst case is the attempt count times the sum of
that timeout and the delay.

## Why a failure stops the join

- A failed capture fails the task, and a failed task stops that host's play. No
  later step of the stage runs on the host.
- A later step reads the hash through `stdout()`. Evaluation rejects `stdout()`
  of a capture that the stage lists later or not at all
  (`tests/workflow/invalid/capture-listed-later.pkl`,
  `capture-not-in-stage.pkl`). A step that needs the hash therefore cannot be
  written before the gate.
- A capture runs in `check` and `diff` too, because later steps need its
  output. The gate does not skip in those modes, and `check` can spend all the
  retry delays before it fails.

A capture with `runOn` runs once for each host of the stage, so each joining
node has its own gate. A gate that failed for one node does not decide
for another. Do not rely on a first node's failure to stop the others.

## Credentials

- Never pass the bootstrap token or the certificate key as a command argument.
  An argument is visible in the process list of the host.
- Never print them. The gate prints only the CA hash, which is public.
- A secret reaches the host through `File.content` with `core.fnox(...)` or
  another secret function. A file whose content holds a secret must be mode
  `0600` or narrower, and a step that carries a secret is not logged.
- Compose the token from two secret parts with `SecretText.join`. The joined
  value stays a secret and is never a `String`.

## What must exist before the join is wired

Do not add a step that runs `kubeadm join` until all of these exist and are
tested against a disposable cluster:

1. Generation of the bootstrap token and the certificate key, in the secret
   store, never in the workflow text.
2. A confidential way to put them in the join file (see Credentials).
3. Idempotent reconciliation of the bootstrap token. A second run must reuse a
   valid token and must not leave a pile of expired ones.
4. Upload of the control-plane certificates for a control-plane join, and the
   rule for when that upload expires.
5. A `creates` guard on the join command, so a joined node does not join again.
   `Action.creates` is on `main`.
6. Cleanup of the join file on success, on failure and on interruption. The
   language has no step that runs after a failure, so this needs the fix in
   [engine gaps](engine-gaps.md) first. Until then a failed join leaves the
   file, with its secrets, on the host.
7. A check after the join that the node registered. A `Capture` with `retry`
   does this today. `WaitFor` is designed, not built (see
   [blocks and non-goals](blocks-and-non-goals.md)).
8. One gate for each joining node.
