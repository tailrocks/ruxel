# Steps

This page lists every class of the workflow language with its fields. A test compares it with the schema in [`schema/ruxel`](../../schema/ruxel).

- "Required" means that you must give the field.
- "None" means that the field is not set.
- "Empty" means a list or a mapping without entries.

A name such as `linux.User` assumes the import `import "modulepath:/ruxel/Linux.pkl" as linux`. Classes without a prefix need no import in a workflow.
Your own recipes extend the class `Recipe`, which has no fields of its own. [Reuse steps](../guide/write-a-workflow.md#reuse-steps) shows one.
[Support](support.md) states for each step what `check` and `diff` do, and how it is tested. [Write a workflow](../guide/write-a-workflow.md) has examples.

## Hosts and stages

### `Host`

A server.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name in the output. Lower-case letters, digits, and `-`. `localhost` and `all` are reserved. |
| `address` | required | IPv4 or IPv6 address. A DNS name is refused. |
| `sshHost` | none | Name for the `ssh` command when it is not `address`, such as an alias from your SSH configuration. It must resolve to an IP address there. |
| `user` | `"root"` | Login account. |
| `port` | `22` | SSH port, 1 to 65535. |

### `Stage`

Steps that run on a list of hosts. The next stage starts when this stage has finished on all its hosts.

| Field | Default | Meaning |
|---|---|---|
| `title` | required | Name in the output. |
| `hosts` | required | At least one host, each host once. |
| `steps` | empty | Steps, in the order in which they run. |

## Fields of all steps

### `Step`

Every step on this page has these fields.

| Field | Default | Meaning |
|---|---|---|
| `title` | none | Name in the output. Ruxel makes one from the other fields when you give none. |
| `tags` | empty | Labels that `--tags` selects. |

## Files

### `File`

A file with exactly this content. Its directory must exist.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | Absolute path. |
| `content` | required | The complete content. It can contain the output of a `Capture`, values of `currentHost`, and secrets. |
| `mode` | `"0644"` | Permissions. A file with a secret needs `"0600"` or less. |
| `owner` | none | Account name. Without it, an existing file keeps its owner. |
| `group` | none | Group name. Without it, an existing file keeps its group. |
| `validate` | empty | Command that must accept the new content before it replaces the file, as a list of the program and its arguments. `%s` stands for the path of the new content. |

`check` and `diff` do not run `validate`.

### `Directory`

A directory.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | Absolute path. |
| `mode` | `"0755"` | Permissions. |

### `Symlink`

A symbolic link.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | Path of the link. |
| `target` | required | Absolute path to which it leads. |

### `Absent`

A path that must not exist.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | Absolute path. System directories such as `/etc` and `/home` are refused. |
| `recursive` | `false` | Removes a directory with its content. Without it, only an empty directory is removed. |

### `EnsureLine`

One line that must be in a file.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | The file. |
| `line` | required | The line. |
| `regexp` | none | Regular expression that finds the line to replace. Without it, Ruxel looks for `line` itself. |

### `ReplaceLine`

Replaces every match of a regular expression in a file.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | The file. |
| `regexp` | required | Regular expression. |
| `replace` | none | New text. Without it, the matches are deleted. |

The step fails when a second pass over the result would change the file again. Choose an expression that does not match its own result, or a result that stays the same.

## Programs

### `Action`

`Command`, `Script`, and `FetchedScript` have these fields. [When a program runs](../design/workflow-language.md#when-a-command-runs) explains how `creates` and `onChangeOf` work together.

| Field | Default | Meaning |
|---|---|---|
| `creates` | none | Skips the program when this path exists. |
| `onChangeOf` | empty | Runs the program only when one of these earlier steps changed something. |
| `changes` | `"always"` | What a successful run reports: `"always"`, `"never"`, or `new UnlessOutput { … }`. |
| `environment` | empty | Environment variables. A value is text or a secret. |

### `UnlessOutput`

A run reports a change unless the output contains this text. Set exactly one field.

| Field | Default | Meaning |
|---|---|---|
| `stdoutContains` | none | Text in the standard output. |
| `stderrContains` | none | Text in the error output. |

### `Command`

A program with arguments. No shell reads them.

| Field | Default | Meaning |
|---|---|---|
| `run` | required | Program and arguments. |

It also has the fields of `Action`.

### `Script`

A Bash script. It runs with `set -euo pipefail`.

| Field | Default | Meaning |
|---|---|---|
| `bash` | required | The script. |

It also has the fields of `Action`.

### `FetchedScript`

Downloads a script over HTTPS and runs it with Bash.

| Field | Default | Meaning |
|---|---|---|
| `url` | required | Address. Only `https://` is accepted. |
| `dest` | required | File to which the script is written. |
| `args` | empty | Arguments of the script. |

It also has the fields of `Action`. It does not compare the script with a checksum.

### `Capture`

A Bash script that only reads. Later steps use its output through `stdout()`.

| Field | Default | Meaning |
|---|---|---|
| `bash` | required | The script. It runs with `set -euo pipefail`. |
| `runOn` | none | Runs the script on this host instead of the hosts of the stage. |
| `becomeUser` | none | Linux account that runs the script. |
| `retry` | `new Retry {}` | How often to try again. |

It runs in `check` and `diff` too, so it must not change the server. When it fails, the stage stops on that host.

### `Retry`

How a `Capture` repeats until it succeeds.

| Field | Default | Meaning |
|---|---|---|
| `attempts` | `1` | Number of attempts, 1 to 100. |
| `delay` | `5.s` | Time between attempts, in whole seconds. |

### `Notice`

Prints a message on your machine.

| Field | Default | Meaning |
|---|---|---|
| `message` | required | The text. It can contain the output of one `Capture`. The step then prints only when that output is not empty. |

## Secrets

### `FetchSecret`

Reads a file on one host and stores it in fnox on your machine.

| Field | Default | Meaning |
|---|---|---|
| `fromPath` | required | File on the host. |
| `runOn` | required | The host. |
| `fnoxKey` | required | Key in fnox. Upper-case letters, digits, and `_`. |

It works only in `apply`.

### `OnePasswordOptions`

Last argument of `core.onePassword(vault, item, field, options)`.

| Field | Default | Meaning |
|---|---|---|
| `section` | none | Section of the item that has the field. |

## Linux

### `linux.User`

A Linux account.

| Field | Default | Meaning |
|---|---|---|
| `user` | required | Account name. |
| `shell` | none | Login shell. It must exist on the server. |
| `home` | none | Home directory. A new account gets one, also without this field. |
| `group` | none | Primary group. |
| `groups` | none | All other groups, written as `groups = new Listing { "adm" }`. The account leaves every group that is not in the list. Without the field, Ruxel leaves the groups alone. |
| `uid` | none | Numeric ID, 1 to 60000. |
| `system` | `false` | Makes a new account a system account. |
| `state` | `"present"` | `"present"` or `"absent"`. |
| `removeHome` | `false` | Removes the home directory together with the account. |

The step sets no password and no SSH key.

To remove an account, give its `uid`, which must be 1000 or more. `root` cannot be removed.

### `linux.Group`

A Linux group.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Group name. |
| `gid` | none | Numeric ID, 1 to 60000. |
| `state` | `"present"` | `"present"` or `"absent"`. |

### `linux.Sysctl`

A kernel parameter. It is written to a file for the next boot and set in the running kernel.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Parameter, such as `vm.swappiness`. |
| `value` | required | Value on one line. |
| `path` | `"/etc/sysctl.d/90-ruxel.conf"` | File that holds the parameter. The system must read it at boot. |

### `linux.Timezone`

The time zone of the server.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name such as `Etc/UTC`. |

### `linux.GitCheckout`

A Git repository at one commit, over HTTPS.

| Field | Default | Meaning |
|---|---|---|
| `repository` | required | Address that starts with `https://`. |
| `path` | required | Directory. |
| `commit` | required | Complete commit ID, 40 or 64 characters. |

### `linux.GitBranch`

A Git repository that follows a branch, over SSH.

| Field | Default | Meaning |
|---|---|---|
| `repository` | required | SSH address. |
| `path` | required | Directory. |
| `branch` | required | Branch name. A tag or a commit ID is refused. |
| `acceptHostKey` | `false` | Accepts the host key of the Git server on the first connection. |

Local changes in the directory make the step fail.

### `linux.IptablesRule`

One iptables rule.

| Field | Default | Meaning |
|---|---|---|
| `chain` | required | Chain, such as `INPUT`. |
| `destination` | none | Destination address or network. |
| `protocol` | `"all"` | `"all"`, `"tcp"`, `"udp"`, `"icmp"`, or `"icmpv6"`. |
| `outInterface` | none | Outgoing network interface. |
| `jump` | `"DROP"` | `"DROP"`, `"ACCEPT"`, `"REJECT"`, or `"LOG"`. |
| `ipVersion` | `"ipv4"` | `"ipv4"` or `"ipv6"`. |
| `state` | `"present"` | `"present"` or `"absent"`. |

It has no field for a source address or a port.

## Debian and Ubuntu

### `debian.AptPackageIndex`

Downloads the package lists. It never reports a change.

A workflow cannot have this step before an `AptSystemUpgrade` on the same host, also not in another stage, because `check` could not predict the upgrade. Refresh the lists in a workflow of its own and run it first.

### `debian.AptPackages`

Packages that must be installed.

| Field | Default | Meaning |
|---|---|---|
| `names` | required | Each entry is `name`, `name=version`, `name:arch`, or `name:arch=version`. |
| `latest` | `false` | Upgrades the packages on every run. |
| `hold` | `false` | Keeps the packages at their installed version with `apt-mark hold`. The step never removes a hold. |

### `debian.AptSystemUpgrade`

Upgrades all installed packages with the package lists that the server has.

| Field | Default | Meaning |
|---|---|---|
| `autoremove` | `false` | Also removes packages that nothing needs. |

### `debian.AptRepository`

A signed package repository.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name of the source file and the key file. |
| `url` | required | Address that starts with `https://`. |
| `suite` | required | Distribution such as `"stable"`, or a path that ends with `/`. |
| `components` | empty | Components such as `"main"`. Required for a distribution. |
| `signingKey` | required | Public key as ASCII text. |
| `architectures` | empty | Architectures such as `"amd64"`. Without it, apt decides. |

To install from it, write the repository, an `AptPackageIndex`, and the `AptPackages` in this order in one stage. Ruxel refuses them in separate stages of one host.

### `debian.AptPreference`

A version preference in `/etc/apt/preferences.d/`.

| Field | Default | Meaning |
|---|---|---|
| `package` | required | Package name, optionally with an architecture or a `*` at the end. |
| `pin` | required | Text after `Pin:`, such as `"version 1.2.*"`. |
| `priority` | required | -1, or 1 to 32767. |

### `debian.DebconfEntry`

The answer to a question of a package installation.

| Field | Default | Meaning |
|---|---|---|
| `package` | required | Package name. |
| `question` | required | Name of the question. |
| `type` | required | `"string"`, `"boolean"`, `"select"`, `"multiselect"`, `"password"`, or `"note"`. |
| `value` | required | Text on one line, or `debian.secretAnswer(…)`. A password must be a secret. |

## systemd

### `systemd.Service`

A systemd service.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name of the service, with or without `.service`. |
| `enabled` | `true` | Starts at boot. |
| `running` | `true` | Runs now. `false` stops it. |
| `restartOnChangeOf` | empty | Restarts the service at the end of the stage when one of these earlier steps changed something. |
| `reloadOnChangeOf` | empty | Reloads the service in the same case. A service has restart steps or reload steps, never both. |

The step does not write the unit file and does not run `systemctl daemon-reload`.

### `systemd.SystemdTimer`

A systemd timer. Ruxel writes its unit file.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name without `.timer`. |
| `service` | none | Service that the timer starts. Without it, the service has the name of the timer. |
| `onCalendar` | none | Calendar expression, such as `"*-*-* 03:00:00"`. |
| `onBoot` | none | Time after boot, such as `5.min`. |
| `repeat` | none | Time between two runs. It needs `onCalendar` or `onBoot` for the first run. |
| `persistent` | `false` | Runs at the next start when a calendar run was missed. |
| `enabled` | `true` | Starts at boot. |
| `running` | `true` | Is active now. |

Write the service unit with `File`.

## Storage

### `storage.VolumeGroup`

An LVM volume group.

| Field | Default | Meaning |
|---|---|---|
| `vg` | required | Name. |
| `devices` | required | Disks, as paths. A disk that is missing from an existing group is added to it. |
| `allowExtend` | `false` | Must stay `false`. It does not prevent the addition of a listed disk. |

A disk that already has a signature makes the step fail.

### `storage.LogicalVolume`

An LVM logical volume that takes all free space of its group.

| Field | Default | Meaning |
|---|---|---|
| `vg` | required | Volume group. |
| `lv` | required | Name. |
| `size` | `"+100%FREE"` | No other value is accepted. |
| `resizefs` | `true` | Grows the filesystem together with the volume. |

### `storage.Filesystem`

An XFS filesystem.

| Field | Default | Meaning |
|---|---|---|
| `dev` | required | Device path. |
| `resizefs` | `true` | Grows the filesystem to the size of the device. An XFS filesystem that exists must then be mounted. |

A device that has another filesystem is refused.

### `storage.Mount`

A mounted filesystem with an entry in `/etc/fstab`.

| Field | Default | Meaning |
|---|---|---|
| `src` | required | `UUID=…`, as text or from a `Capture`. |
| `path` | required | Mount point. |
| `fstype` | `"xfs"` | Filesystem type. |
| `opts` | `"defaults"` | Mount options. |

## PostgreSQL

### `postgres.Role`

A PostgreSQL role.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name, or `postgres.secretName(…)`. |
| `password` | required | `postgres.secretPassword(…)`. Plain text is refused. |
| `roleAttrFlags` | none | Attributes such as `"LOGIN CREATEDB"`, separated by commas or spaces. Without the field, a new role can log in. With the field, list `LOGIN` too. |
| `loginUser` | none | PostgreSQL role that Ruxel logs in as. |
| `loginDb` | none | Database that Ruxel connects to. Without it, `psql` uses the database with the name of the login role. |
| `loginPort` | none | Port of the server. |
| `becomeUser` | none | Linux account that runs `psql`, usually `postgres`. |

### `postgres.Database`

A PostgreSQL database.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name. |
| `owner` | none | Role that owns it: a name, or `postgres.secretName(…)`. |
| `loginUser` | none | PostgreSQL role that Ruxel logs in as. |
| `loginDb` | none | Database that Ruxel connects to. Without it, `psql` uses the database with the name of the login role. |
| `loginPort` | none | Port of the server. |
| `becomeUser` | none | Linux account that runs `psql`, usually `postgres`. |

### `postgres.Schema`

A schema in a database.

| Field | Default | Meaning |
|---|---|---|
| `name` | required | Name. |
| `loginDb` | required | Database that has the schema. |
| `owner` | none | Role that owns it: a name, or `postgres.secretName(…)`. |
| `loginUser` | none | PostgreSQL role that Ruxel logs in as. |
| `loginPort` | none | Port of the server. |
| `becomeUser` | none | Linux account that runs `psql`, usually `postgres`. |

### `postgres.Privilege`

Privileges of one role.

| Field | Default | Meaning |
|---|---|---|
| `loginDb` | required | Database in which the privileges are granted. |
| `type` | required | `"database"`, `"schema"`, `"table"`, or `"default_privs"`. |
| `privs` | required | One privilege such as `"CONNECT"`, or several. |
| `objs` | empty | Names of the schemas. For tables, `ALL_IN_SCHEMA`. Leave it out for a database and for default privileges. |
| `schema` | none | Schema of the tables or of the default privileges. |
| `role` | required | Role that receives the privileges: a name, or `postgres.secretName(…)`. |
| `targetRoles` | empty | Roles whose future tables get the default privileges. |
| `loginUser` | none | PostgreSQL role that Ruxel logs in as. |
| `loginPort` | none | Port of the server. |
| `becomeUser` | none | Linux account that runs `psql`, usually `postgres`. |

### `postgres.PgHbaFile`

The access file `pg_hba.conf`. Make it with `postgres.renderPgHba(rules, path)`, which checks the rules.

| Field | Default | Meaning |
|---|---|---|
| `path` | required | Path of the file. |
| `rules` | empty | Rules, in order. The first match decides. |

The file has mode `0640` and belongs to `postgres`.

### `postgres.PgHbaRule`

One rule of the access file.

| Field | Default | Meaning |
|---|---|---|
| `type` | required | `"local"`, `"host"`, `"hostssl"`, or `"hostnossl"`. |
| `database` | required | Database names, separated by commas, or a keyword such as `all`. |
| `user` | required | Role names, separated by commas, `all`, or a secret name. |
| `address` | none | Network of the clients. Required except for `"local"`, which has none. |
| `method` | required | Method such as `scram-sha-256`, `peer`, or `reject`. |

### `postgres.PendingRestartNotice`

Prints a message when PostgreSQL needs a restart.

| Field | Default | Meaning |
|---|---|---|
| `output` | required | Output of a `Capture` that lists the changed settings. |
| `version` | required | Major version, such as `"17"`. |
| `cluster` | `"main"` | Cluster name. |

It never restarts PostgreSQL.
