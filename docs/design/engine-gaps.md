# Engine gaps

This page records gaps between what a workflow author needs and what the
engine does, found while writing a Kubernetes node-preparation workflow. Each
entry was re-checked against `main` at commit `b5c3050`. Status words:

- **Open.** `main` still has the gap.
- **Closed.** `main` no longer has the gap. The entry names the change and the
  test.

| Gap | Status |
|---|---|
| A download cannot be checked against a checksum | Open |
| A pinned package request is not reconciled by name and version | Closed |
| No step runs after a failed step | Open |

## A download cannot be checked against a checksum

**Status: open.**

The engine's `GetUrl` operation has two fields, `dest` and `url`
(`class GetUrl` in `schema/ruxel/engine/Engine.pkl`). The agent module
(`crates/ruxel-agent/src/modules/get_url.rs`) reads only those two
parameters. It fetches into a private staging file, compares the bytes with the
destination and publishes them only when they differ. It does not verify that
the bytes are the ones the author meant.

The workflow language has no download step. The only class that lowers to
`GetUrl` is `FetchedScript` in `Core.pkl`, which runs what it fetched. A
workflow that must install a pinned release artifact, such as a runtime
tarball, cannot state the digest it expects.

Until the gap is closed, a site can verify a download in a `Script` step, which
runs under `set -euo pipefail`, so a failed `sha256sum --check` stops the host's
play. The author must keep the digest next to the URL.

Proposed shape of the fix, not built:

- An optional `checksum` field on `GetUrl`, written as an algorithm and a hex
  digest.
- The agent hashes the staged file and publishes it only on a match. On a
  mismatch the step fails and the destination keeps its old bytes.
- A workflow-language download step that requires the digest, so an author
  cannot omit it.

## A pinned package request is not reconciled by name and version

**Status: closed.**

An earlier engine looked up a request such as `name=version` as a complete
package name, so a second run of a pinned install reported a change. `main`
parses the request as a package plus an exact version
(`PackageRequest` in `crates/ruxel-agent/src/system_state/apt_request.rs`) and
compares it with the installed version.

Two tests in `crates/ruxel-agent/src/modules/apt/tests/pins.rs` pin the
behavior:

- `installed_exact_pin_is_unchanged_without_running_apt` runs apt zero times
  when the pin is installed, in `check` and in `apply`.
- `pinned_install_converges_then_reports_no_change` reports a change on the
  first run and none on the second.

The change that closed the gap is `8f2487b99`, "Reconcile apt packages through
exact selectors only" (#69, 2026-11-10). The `hold` field of `debian.AptPackages` came later (#93) and keeps a
pinned package at its version.

`Debian.pkl` documents `debian.AptPackageIndex` as never reporting a change,
so a package index refresh does not make a repeated run report one.

## No step runs after a failed step

**Status: open.**

The engine schema has a block with an `always` list, and the controller runs it
after the block's tasks, including when a task
fails (the test `retry_delegation_and_unrescued_always` in
`crates/ruxel-engine/src/controller/tests/flows.rs`). `Lowering.pkl` uses it
for one case only: removing the temporary candidate of a `File` with `validate`
and a secret.

The workflow language has no field that exposes it. An author cannot write
"remove this file whether the previous steps passed or failed". A step that
writes a secret to a file and a later step that deletes it leave the file on
the host when a step between them fails. See
[join readiness](join-readiness.md).

Proposed shape of the fix, not built: a cleanup list on a stage or a step
that lowers to `always`. It must accept only steps that never read a capture
from the failed part, because those results may not exist.
