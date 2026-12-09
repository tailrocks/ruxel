# Blocks and non-goals

This page lists the step classes ("blocks") that are designed but absent from
`schema/ruxel/`, and the decisions not to build certain classes. Status words
mean:

- **Built.** The class is in `schema/ruxel/` on `main`.
- **Designed.** This page states the design. No class, lowering or agent code
  exists on `main`.
- **Not started.** Only the need is recorded.

Nothing here promises a delivery date. A designed block follows the rules in
[workflow language](workflow-language.md): typed fields, a stated change rule,
and identity by settings.

## Designed blocks

| Block | Status | Today |
|---|---|---|
| `HelmRelease` | Designed | No `helm` code in the schema, lowering or agent. Run `helm` through `Command` with `creates` or `changes`. |
| `KubernetesManifest` | Designed | No `kubectl` code. Same workaround. |
| `KubernetesConnection` | Designed | Not present. |
| `WaitFor` | Designed | A `Capture` with `retry` blocks until a read succeeds. |
| `MiseTools` and a mise command wrapper | Designed | Not present. |
| fnox and 1Password secret references | Built | `core.fnox`, `core.fnoxGenerated`, `core.onePassword`, `core.onePasswordReference`, `FetchSecret` in `Core.pkl`. |
| Site policy for the store `apply` may read | Not started | The engine resolves the providers `fnox`, `fnox-generated`, `op`, `command` and `synthetic`. No setting restricts them per site. |

### Kubernetes layer

Kubernetes support is two generic blocks and recipes, not a cluster
installer. The reason is the same as for the non-goals below: the parts that
change every release stay in recipes, and the stable parts become blocks.

`HelmRelease` takes a name, a namespace, a chart, a values document, a wait
flag, a timeout and a connection. The design rules:

- The chart is one typed value: either an OCI reference pinned by digest, or a
  repository URL with a chart name, a version and a mandatory SHA-256 of the
  chart archive. A version alone is not a pin, because a repository can
  republish an archive under the same version.
- Values are written to a temporary file with mode `0600` and passed by path,
  never as a command argument. A secret may be interpolated into the values as
  in `File.content`.
- The step installs a missing release and upgrades one whose chart digest or
  values hash differs. It reports a change exactly then.
- `check` and `diff` read the installed release and report the pending install
  or upgrade. Without cluster access they report unknown, never "no change".
- Identity is the connection, the name and the namespace. Two steps for one
  release with different settings conflict.

`KubernetesManifest` applies a manifest from a file or inline content through
the same connection and follows the same identity and check rules.

### WaitFor

`WaitFor` is the one readiness primitive. It takes exactly one probe (an HTTP
probe, a TCP probe, a command probe or a Kubernetes resource condition), a
timeout and an interval. The design rules:

- It produces no output. A value that a later step needs stays a `Capture`.
- In `check` and `diff` it reports pending and never fails the plan for an
  unready target.
- In `apply` it reports no change, runs where written, and cannot appear in
  `onChangeOf`, `restartOnChangeOf` or `reloadOnChangeOf`.
- When the timeout expires, the stage fails.

### mise tools

`MiseTools` writes a user's mise configuration and installs the listed tools,
and reports a change only when the files or installed versions differ. A
command wrapper runs a program under the user's mise activation. Neither
exists.

### Secret store policy

The language lets a workflow name either store. A site may allow `apply` to
read only one of them, for example only fnox, with the other copied into it by
an operator step outside the run. The policy belongs to the site, not to the
language: the language never names a forbidden store or host. A site enforces
the policy in its own recipes and review. A built-in switch is not started.

## Decisions not to build

| Not built | Reason |
|---|---|
| `KubeadmInit` and `KubeadmJoin` classes | kubeadm's configuration schema and phases change every Kubernetes release. The stable parts are a rendered file, a secret, a guarded command and a capture, which recipes compose. Recipes carry the churn. |
| A class named after a product (a database server, a compose tool, a monitoring agent) | Such a class is used by one or two workflows and composes from `File`, `Command` and `Capture`. A class is added when a second consumer needs the same typed surface. |
| A generic `when` field or `Assert` step in the workflow language | Guards written as expressions fail with a stack trace instead of a message. Typed fields, `creates`, `changes` and a read-only `Capture` that fails the stage replace them. The engine schema keeps its own `when` and `Assert`. |
| A destructive-gate field on a block | A boolean that an operator flips in the same command adds no safety. The gate is a separate retirement workflow, and the lowering floors (for example the roots `Absent` never removes) are the hard limit. |
| An nftables rule block | A ruleset is one owned file. `File` with `validate` and a unit file is already the readable form. `IptablesRule` exists because iptables has no single-file form. |
