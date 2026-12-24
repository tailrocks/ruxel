# Known limits

This page lists what Ruxel cannot do today. It covers the workflow language and the program on the `main` branch.

## Systems

- Package steps use `apt`. No step exists for `dnf`, `pacman`, `apk`, or other package managers.
- Service steps use systemd.
- No step removes a package. Use a `Command` with `apt-get`.
- `Directory` has no field for the owner or the group.
- The repository builds a portable agent for x86-64 Linux only. For an ARM server, build `ruxel-agent` on an ARM Linux machine.
- The only published download is a preview from August 2026. It is older than the Pkl language and cannot run a current workflow.

## Connections

- Ruxel refuses a jump host. `ProxyJump` and `ProxyCommand` in your SSH configuration stop the connection.
- The address must be a literal IP address. An alias from your SSH configuration works when its `HostName` is an IP address. A DNS name does not work.
- When a host cannot be reached, the output hides the names and results of the other hosts of this run. [Find out why a connection failed](guide/run-a-workflow.md#find-out-why-a-connection-failed) explains it.
- One host that cannot be reached also affects the others: the servers that run a step in this run are marked as if they had received a secret. Later runs hide their output and skip no step. To run without the host, select the others with `--hosts`.
- SSH asks no questions, so a key with a passphrase must be in your SSH agent.
- Log in as `root`. No step uses `sudo`. `Capture` and the PostgreSQL steps `Role`, `Database`, `Schema`, and `Privilege` have a field `becomeUser`, which goes from `root` to another account. No other step has it.

## Running

- A step has no time limit. A command that never returns blocks its host.
- `ruxel` does not handle Ctrl-C itself. After an interruption, check that no program that the agent started still runs on the server before you run Ruxel again.
- No step reboots a server and waits for it.
- When a step fails, the later steps of the stage do not run on that host. The language has no cleanup step that runs after a failure. If one step writes a secret to a file and a later step deletes the file, a failure between them leaves the file on the server.
- Only a `Capture` can retry. To wait until a program is ready, use a `Capture` with `retry`.
- A condition on `currentHost` in Pkl is always false and gives no error. [Give each server its own value](guide/write-a-workflow.md#give-each-server-its-own-value) shows what works.
- An error of a type or a field can lack the line and the step.
- `plan`, `check`, `diff`, and `apply` print only a general message when a file has a mistake, because a Pkl message can contain values from the file. Run `ruxel config dump FILE` to read the message.

## Files and downloads

- No step downloads a file to a path. `FetchedScript` downloads a script and runs it, and it cannot compare the script with a checksum. To install a pinned file, download it in a `Script` step and check it there with `sha256sum --check`.
- A `Copy` operation of the engine sends at most 32 MiB of source files for each task. One message to the agent is at most 64 MiB.
- Ruxel has no step for Kubernetes, Helm, or container images. Run their programs with `Command`.
- The language has no step for authorized SSH keys. Write the file with `File`.

## Firewall

- `IptablesRule` manages single iptables rules. Nothing saves the rules for the next boot.
- Ruxel has no step for nftables. Write the ruleset with `File` and check it with `validate`.

## Disks

- `LogicalVolume` takes all free space of its volume group. It accepts no other size.
- `VolumeGroup` never extends a group. It fails when a group that exists lacks a listed disk. It never removes a disk.
- `Filesystem` makes XFS only. It refuses a device that already has another filesystem.
- Growth of a mounted XFS filesystem is tested only with a simulated kernel call, never on a real mounted disk. It needs 64-bit Perl on the server with the modules `Config`, `Fcntl`, `Math::BigInt`, and `POSIX`. While it runs, do not freeze or resize the filesystem from another program.

## Secrets

- Secrets come from [fnox](https://fnox.jdx.dev/) or 1Password on the machine where you run `ruxel`. No other store has a function in the language.
- `check` and `diff` do not read the secret stores, so they cannot see that a secret has changed.
- A step that receives a secret is never cached, so it runs on every `apply`. After it, no later step of the run is skipped because of a stored result, on any host.
- Do not depend on Ruxel to hide everything. [Secrets in output and state](secret-provenance.md) states what stays visible.

## Left out on purpose

| Not in the language | Reason |
|---|---|
| A step named after a product, such as a monitoring stack | It is a recipe of `File`, `Command`, and `Service` steps. Keep it in your own repository. |
| A step for `kubeadm` | Its configuration changes with each Kubernetes release. |
| A general `when` field or an `Assert` step | Typed fields such as `creates` and `onChangeOf` give clear messages. A read-only `Capture` that fails stops the stage. |
| A switch that permits a dangerous action | A switch that you turn on in the same command adds no safety. |
