# Comparison with Ansible

Ansible and Ruxel both configure servers over SSH from your machine, and both describe the wanted state.
Ansible is mature and does far more. Ruxel is a research project with a small, typed language.
This page helps you choose, and then shows how to move a playbook.

## Differences

| | Ansible | Ruxel |
|---|---|---|
| Language | YAML with Jinja templates. | [Pkl](https://pkl-lang.org), a typed configuration language. |
| Checks before the run | `--syntax-check` reads the structure. `ansible-lint` finds many mistakes. A wrong variable name or type usually appears when the task runs. | The whole workflow is evaluated first. A wrong field name, type, or reference between steps stops the run before the first connection. |
| Decisions during the run | `when`, `until`, `block` and `rescue`, and registered variables in almost every field. | Only `creates`, `onChangeOf`, `Capture`, and `retry`. |
| Needed on the server | Python for most modules. | A Linux system, and `root` over SSH with SFTP. Ruxel copies one program to the server. |
| Work on the server | Sends a module and starts it for each task. | Starts one agent for each host and run, and sends it all tasks. |
| Repeated runs | Every module looks at the server again. | The same. The agent also skips a step when its stored result still holds, except on a server that has received a secret. |
| Order of hosts | By default all hosts finish a task before the next task. Other strategies exist. | Each host goes through a stage at its own speed. All hosts finish a stage before the next stage. The first step with a secret waits for the other hosts. |
| Check and diff | `--check` and `--diff`. Support depends on the module. | `ruxel check` and `ruxel diff`. [Support](reference/support.md) lists each step. |
| Secrets | Ansible Vault, and lookup plugins for many stores. | fnox and 1Password. Ruxel has no encrypted files of its own. |
| Modules | Thousands, for Linux, Windows, network devices, and cloud services. | [Fewer than fifty steps](reference/steps.md) for Linux, with package steps only for `apt`. |
| Extensions | Your own modules and plugins, and collections from Ansible Galaxy. | Recipes in Pkl. A new kind of step needs a change to Ruxel. |
| Escalation | `become` with `sudo` and other methods. | Log in as `root`. |
| Maturity | First released in 2012, widely used, with stable releases and commercial support. | No stable release. The language can change at any time. |

## Choose Ansible when

- You manage production servers.
- You manage Windows, network devices, cloud services, or a Linux distribution without `apt`.
- You log in without `root` or through a jump host.
- You need a module, a plugin, or a role that already exists.
- You need decisions on the server that a Bash script does not express well.

## Consider Ruxel when

- You want to find mistakes in the configuration before anything connects.
- Your servers run Debian or Ubuntu with systemd.
- You can accept breaking changes and test on machines that you can delete.

## Move a playbook

1. Sort your playbooks. Move those that you run again and again. Leave out those that did one job once.
2. Write the inventory as a Pkl module. A group becomes a `Listing<Host>`.
3. Write each play as a `Stage`, and each task as the step in the table below.
4. Write each role as a [recipe](guide/write-a-workflow.md#reuse-steps), a class that extends `Recipe`. Its variables become typed fields.
5. Run `ruxel config dump FILE` with the path of the workflow until it reports no mistake.
6. Run `check` and then `apply` on a machine that you can delete.
7. Run `apply` again. It must report no change. A `Command` or a `Script` needs `creates`, `onChangeOf`, or `changes` for this. [Run a workflow](guide/run-a-workflow.md) explains it.
8. Run `check` on a server that Ansible configured, and look at each reported change. It can be a difference between the playbook and the workflow, or one of the [limits of `check`](guide/run-a-workflow.md), such as a file with a secret or a command without `creates`.

### What replaces what

Ruxel has no step for a module that is not in this table. Write it as a `Command` or a `Script`.

| Ansible | Ruxel |
|---|---|
| Inventory, groups, `group_vars` | A Pkl module with `Host` values, lists, and properties |
| `host_vars` | One stage for each server, made with a `for` generator. [Give each server its own value](guide/write-a-workflow.md#give-each-server-its-own-value) shows it. |
| Play | `Stage` |
| Role, `include_tasks` | `Recipe` |
| Variables, Jinja templates | Pkl values and `\(…)` in text |
| `when`, `loop` with values that are known before the run | Pkl `when` and `for` |
| `when` with a value from the server | `creates`, `onChangeOf`, or an `if` in a `Script` |
| `changed_when` | `changes` of `Command` and `Script`, also with a text in the output that means "no change" |
| `register` | `Capture` and `stdout()`, but only for the content of a `File`, the `src` of a `storage.Mount`, and the text of a `Notice` or a `postgres.PendingRestartNotice`. A later command or condition cannot use the output. Put both parts into one `Script`. |
| `until`, `retries`, `wait_for`, and `uri` that only reads | `Capture` with `retry`. It runs in `check` and `diff` too. |
| `uri` that changes something, such as `POST` | A `Script` with `creates` or `onChangeOf` |
| `delegate_to` | `runOn` of `Capture` and `FetchSecret` |
| `notify` and handlers | `restartOnChangeOf` and `reloadOnChangeOf` run at the end of the stage. `onChangeOf` runs the program at its place in the stage. |
| `block` with `rescue` or `always` | Nothing |
| `become_user` | `becomeUser` on `Capture` and the PostgreSQL steps |
| `apt` with `state: present` or `latest`, or `update_cache` | `debian.AptPackages`, `debian.AptPackageIndex` |
| `apt` with `upgrade` | `debian.AptSystemUpgrade`. Refresh the lists in a separate workflow first. |
| `apt` with `state: absent` | A `Command` with `apt-get` |
| `apt_repository`, `apt_key` | `debian.AptRepository` |
| `debconf` | `debian.DebconfEntry` |
| A file in `/etc/apt/preferences.d` | `debian.AptPreference` |
| `copy`, `template` | `File` |
| `file` | `Directory`, `Symlink`, `Absent`. `Directory` sets no owner or group. |
| `lineinfile`, `replace` | `EnsureLine`, `ReplaceLine` |
| `command`, `shell`, `script` | `Command`, `Script` |
| `get_url` | `FetchedScript` for a script that you download and run. For another file, a `Script` that downloads and checks it. |
| `systemd`, `service` | `systemd.Service`, `systemd.SystemdTimer` |
| `user`, `group` | `linux.User`, `linux.Group` |
| `authorized_key` | `File`, which replaces all keys of the account |
| `sysctl`, `timezone`, `iptables` | `linux.Sysctl`, `linux.Timezone`, `linux.IptablesRule` |
| `git` | `linux.GitCheckout`, `linux.GitBranch` |
| `lvg`, `lvol`, `filesystem`, `mount` | `storage.VolumeGroup`, `storage.LogicalVolume`, `storage.Filesystem`, `storage.Mount` |
| `postgresql_user`, `postgresql_db`, `postgresql_schema`, `postgresql_privs`, `postgresql_pg_hba` | `postgres.Role`, `postgres.Database`, `postgres.Schema`, `postgres.Privilege`, `postgres.renderPgHba` |
| `cron` | `systemd.SystemdTimer`, or a `File` in `/etc/cron.d` |
| `assert`, `stat` | A `Capture` that fails |
| `blockinfile`, `unarchive`, `reboot` | Nothing. Use a `Script`, but do not reboot a server within a run. |
| Ansible Vault | fnox or 1Password |
| `--check`, `--diff`, `--tags`, `--limit` | `check`, `diff`, `--tags`, `--hosts`. The tags `always` and `never` have no special meaning. |
