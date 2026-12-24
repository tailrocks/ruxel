# Moving an Ansible corpus to Ruxel

This page maps the constructs of an Ansible corpus to the workflow language on
`main` and states the rules a migration follows. The mapping covers the
constructs, not any one corpus. A class named here exists in `schema/ruxel/`
unless the row says otherwise.

## Rules

1. **Each mechanism the corpus repeats becomes a named block.** Packages,
   services, files, users, mounts and firewall rules are `AptPackages`,
   `Service`, `File`, `User`, `Mount` and `IptablesRule`. Never copy a
   repeated task as a shell script in a recipe. A `Script` step is for a
   program with no block, and it states when it runs (`creates`,
   `onChangeOf`) and what it reports (`changes`).
2. **A product stack is a site recipe, outside Ruxel.** A monitoring stack, a
   BI tool or a data processor composes from `File`, `Command`, `Service` and a
   readiness read. Ruxel ships no class named after a product, and adds a
   block only when a second consumer needs the same typed fields (see
   [what is left out on purpose](../known-limits.md#left-out-on-purpose)).
3. **A one-off operational playbook is not carried.** A playbook that retires
   one service or pins one image once is history. A migration moves only what
   a person would run again.
4. **A per-server playbook becomes a host entry and a recipe.** The server is a
   `Host` in an inventory module. What the playbook did on it is a recipe with
   typed parameters, used by a stage that lists the host.
5. **A recurring maintenance playbook becomes its own workflow.** Package
   upgrades and service restarts do not belong in the workflow that builds a
   server. Use `AptSystemUpgrade` or `Service` with restart triggers in a
   separate file.

## Construct map

| Ansible | Ruxel on `main` |
|---|---|
| Inventory, groups, `group_vars` | A Pkl module that extends `Core.pkl` and defines `Host` values. A group is a `Listing<Host>`. A variable is a typed field of a class or a module property. |
| Play | `Stage`: a title, a list of hosts and a list of steps. |
| Role, `include_tasks` | `Recipe`: a class with typed parameters and a `steps()` method. |
| `vars`, templates, Jinja | Pkl values and string interpolation, evaluated before the run. |
| `when`, `loop` | Pkl `when` and `for` generators. The language has no run-time `when` field. |
| `apt` with `name`, `state` | `debian.AptPackages` (`name=version` pins, `latest`, `hold`). |
| `apt` with `update_cache` | `debian.AptPackageIndex`. |
| `apt` with `upgrade: dist` | `debian.AptSystemUpgrade`. |
| `apt_repository`, `apt_key` | `debian.AptRepository`, with the armored key as text. |
| `debconf`, apt preferences | `debian.DebconfEntry`, `debian.AptPreference`. |
| `copy`, `template` | `File`, with `validate` for a file a program must accept first. |
| `file` (directory, link, absent) | `Directory`, `Symlink`, `Absent`. |
| `lineinfile`, `replace` | `EnsureLine`, `ReplaceLine`. |
| `command`, `shell`, `script` | `Command` (no shell), `Script` (Bash). Set `creates` or `onChangeOf`. |
| `register` and a later read | `Capture`, read through `stdout()` in `File.content`. |
| `delegate_to` | `Capture.runOn`, and `FetchSecret.runOn`. No other step delegates. |
| `until`, `retries`, `delay` | `Capture.retry`. No other step retries. |
| `wait_for`, `uri` readiness | A `Capture` with `retry`. |
| Handlers, `notify` | `onChangeOf` on a `Command`, and `restartOnChangeOf` or `reloadOnChangeOf` on a `Service`. |
| `systemd` | `systemd.Service`, `systemd.SystemdTimer`. |
| `user`, `group` | `linux.User`, `linux.Group`. |
| `authorized_key` | No block. The engine schema has an `AuthorizedKey` operation that no workflow class lowers to. |
| `sysctl`, `timezone`, `git`, `iptables` | `linux.Sysctl`, `linux.Timezone`, `linux.GitCheckout`, `linux.IptablesRule`. |
| `lvg`, `lvol`, `filesystem`, `mount` | `storage.VolumeGroup`, `storage.LogicalVolume`, `storage.Filesystem`, `storage.Mount`. |
| `postgresql_*` | `postgres.Role`, `Database`, `Schema`, `Privilege`, `PgHbaFile`. |
| `get_url` | No general block. `FetchedScript` downloads and runs. See [files and downloads](../known-limits.md#files-and-downloads). |
| Vault, lookups | `core.fnox(...)`, `core.onePassword(...)`. A secret is a `SecretText` and never a `String`. |
| `--tags` | `tags` on a step or a recipe, and `ruxel apply --tags`. |
| `--check`, `--diff` | `ruxel check`, `ruxel diff`. Read [idempotency and verification](idempotency-and-verification.md) for what they prove. |

A construct with no row has no counterpart on `main`. Write it as a `Command` or
`Script` step and record the missing block as a design note.

## Migration steps

1. Sort the playbooks into three piles: repeatable server setup, product
   stacks, and one-offs. Carry only the first. Keep the second in a site
   repository as recipes. Drop the third.
2. Write each pile-one playbook as a workflow with one stage for each
   host class. Name every repeated mechanism with a block from the map.
3. Run `ruxel plan`, then `check` against a disposable host, then `apply`
   twice. The second `apply` must report no change except where a step's
   stated semantics say otherwise.
4. Delete the playbook in the same change that adds its workflow. Do not keep
   both as the source of truth.
