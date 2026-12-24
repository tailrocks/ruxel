# Support

This page states for each step what `check` does, whether `diff` shows text, and how the step is tested.
A test makes sure that every step is listed. The other columns were written from the code and its tests, and no test compares them.

## What the tests prove

No test in this repository installs a real package with `apt` or controls a real systemd service.
Try a workflow on a machine that you can delete before you use it.

| Word in the tables | Meaning |
|---|---|
| files | Tests of the agent use temporary files. |
| stand-in | Tests replace the system program, such as `apt-get`, or the call to it. |
| program | Tests run the real program, such as `git`. |
| agent | The acceptance suite sends the operation to a real agent process on a test machine. |
| container | A test with a real program in Docker exists. The automatic checks do not run it. |
| copy | The step writes files with the operation of `File`, and the tests of `File` cover that part. |
| none of its own | Only the operation that the step uses is tested. |

## Systems

- Ruxel does not check which distribution a server has. On a system without `apt`, a package step fails because a program is missing.
- The repository has a portable agent for x86-64. An agent for ARM is not tested.
- One run uses one agent file, so all servers of a run must have the same architecture. For two architectures, run twice with `--hosts` and `--agent`.
- Every server needs an SSH server with SFTP and the usual GNU programs, such as `sha256sum`, `stat`, `mkdir`, and `chmod`.

## Rules for all steps

- `check` and `diff` look at the server as it is. They do not see what an earlier step would create, with a few exceptions such as a new group for a new user.
- `diff` prints the complete old and new text of a file. The old text can hold a secret that was on the server before.
- When you delete a step from a workflow, Ruxel does not undo it on the server.
- After a step with a secret, the agent marks the server. From then on the output hides the names and results of later steps, and the agent skips no step because of a stored result. Both hold for later runs too. The mark is not limited to the server with the secret: every server that runs a later step of the same run gets it, and so does every server that runs a step in a run in which another host cannot be reached. [Durable agent state](../secret-provenance.md#durable-agent-state) explains the mark.

## Any Linux

| Step | `check` | Text in `diff` | Tests | Know before you use it |
|---|---|---|---|---|
| [`FetchSecret`](steps.md#fetchsecret) | Says that the value is known only after `apply`. | no | stand-in | The file must hold text. |
| [`File`](steps.md#file) | Exact. Does not run `validate`. Reports a file with a secret as a change in almost every case. | yes | files, agent | Sets the mode `0644` on an existing file when you give no mode. |
| [`Directory`](steps.md#directory) | Exact. | no | agent | Also makes the parent directories. |
| [`Symlink`](steps.md#symlink) | Exact. | no | files, agent | Replaces an existing file at the path without a copy. |
| [`Absent`](steps.md#absent) | Exact. | no | files, agent | Refuses system directories and mount points. |
| [`EnsureLine`](steps.md#ensureline) | Exact. Fails when the file does not exist. | yes | files, agent | Removes other lines that match `regexp`. |
| [`ReplaceLine`](steps.md#replaceline) | Exact. Fails when the file does not exist. | yes | files, agent | Refuses an expression that matches the empty text. |
| [`Command`](steps.md#command) | Does not run the program. Reports a change, except when `creates` exists, when no step in `onChangeOf` changes, or with `changes = "never"`. | no | program, agent | Runs on every `apply` without `creates` or `onChangeOf`. |
| [`Script`](steps.md#script) | As `Command`. | no | program, agent | Needs Bash. |
| [`Capture`](steps.md#capture) | Runs the script. | no | agent | Nothing prevents a script that changes the server. |
| [`FetchedScript`](steps.md#fetchedscript) | As `Command` for the script. Reports the download as a change when the file is missing. | no | stand-in | Needs `curl` or `wget`. Runs on every `apply` without `creates` or `onChangeOf`. |
| [`Notice`](steps.md#notice) | Exact. | no | agent | Never reports a change. |
| [`linux.Timezone`](steps.md#linuxtimezone) | Exact. | no | files, stand-in | Needs `timedatectl`. |
| [`linux.Sysctl`](steps.md#linuxsysctl) | Exact. Compares the file and the running kernel. | no | files | Refuses a parameter that another file overrides at boot. |
| [`linux.User`](steps.md#linuxuser) | Exact. | no | stand-in | Needs `useradd` and the related programs. |
| [`linux.Group`](steps.md#linuxgroup) | Exact. | no | stand-in | Refuses to remove the primary group of an account. |
| [`linux.GitCheckout`](steps.md#linuxgitcheckout) | Asks the Git server. Assumes that a first clone works. | no | program | Fails when the directory has local changes or untracked files. |
| [`linux.GitBranch`](steps.md#linuxgitbranch) | As `linux.GitCheckout`. | no | program | Each `apply` moves to the newest commit of the branch. |
| [`linux.IptablesRule`](steps.md#linuxiptablesrule) | Exact. | no | stand-in | The rule is gone after a reboot. |

## Debian and Ubuntu

| Step | `check` | Text in `diff` | Tests | Know before you use it |
|---|---|---|---|---|
| [`debian.AptPackageIndex`](steps.md#debianaptpackageindex) | Does not download the lists. | no | none of its own | Never reports a change. |
| [`debian.AptPackages`](steps.md#debianaptpackages) | Uses the package lists on the server, which can be old. Fails when the server has none. | no | stand-in | Does not accept virtual packages. Never removes a package. |
| [`debian.AptSystemUpgrade`](steps.md#debianaptsystemupgrade) | Simulates the upgrade with the lists on the server, which can be old. | no | stand-in | Fails when any package is held. |
| [`debian.AptPreference`](steps.md#debianaptpreference) | Exact. | yes | copy | Writes only its own file. |
| [`debian.DebconfEntry`](steps.md#debiandebconfentry) | Exact when `debconf-get-selections` is installed. Otherwise it always reports a change. For a secret, it reports a change in almost every case. | no | stand-in | Set the answer before the step that installs the package. |
| [`debian.AptRepository`](steps.md#debianaptrepository) | Exact for the files. | yes | copy | Does not download the package lists. |

## Systems with systemd

| Step | `check` | Text in `diff` | Tests | Know before you use it |
|---|---|---|---|---|
| [`systemd.Service`](steps.md#systemdservice) | Exact. A unit that is not installed yet counts as stopped and disabled, so it is a change only when the step wants it running or enabled. | no | stand-in | Does not reload systemd after a unit file changes. |
| [`systemd.SystemdTimer`](steps.md#systemdsystemdtimer) | Exact. | yes | copy, stand-in | Does not make the service. |

## LVM and XFS

| Step | `check` | Text in `diff` | Tests | Know before you use it |
|---|---|---|---|---|
| [`storage.VolumeGroup`](steps.md#storagevolumegroup) | Needs the LVM programs. For a new group, it does not look at the disks, so a wrong path fails only in `apply`. | no | stand-in | Adds a listed disk that is missing from an existing group. |
| [`storage.LogicalVolume`](steps.md#storagelogicalvolume) | The volume group must exist. | no | stand-in | Grows the volume when its group has free space. |
| [`storage.Filesystem`](steps.md#storagefilesystem) | Exact. The device must exist. | no | files, program | With `resizefs`, an XFS filesystem that exists must be mounted. |
| [`storage.Mount`](steps.md#storagemount) | Exact. | no | stand-in | Has no way to unmount or to remove the entry. |

## PostgreSQL on Linux

| Step | `check` | Text in `diff` | Tests | Know before you use it |
|---|---|---|---|---|
| [`postgres.Role`](steps.md#postgresrole) | Reports a change for an existing role in almost every case, because `check` does not read the secret with the password and compares an invented one. | no | stand-in, container | Never removes a role. |
| [`postgres.Database`](steps.md#postgresdatabase) | Exact. With a secret owner, it reports a change in almost every case. | no | stand-in, container | Never removes a database. |
| [`postgres.Schema`](steps.md#postgresschema) | The database must exist. With a secret owner, it reports a change in almost every case. | no | stand-in, container | Never removes a schema. |
| [`postgres.Privilege`](steps.md#postgresprivilege) | The database and the objects must exist. | no | stand-in, container | Never takes a privilege away. |
| [`postgres.PgHbaFile`](steps.md#postgrespghbafile) | Exact. With a secret name, it reports a change in almost every case. | yes | copy | Replaces the complete file. Does not reload PostgreSQL. |
| [`postgres.PendingRestartNotice`](steps.md#postgrespendingrestartnotice) | Exact. | no | none of its own | Never restarts PostgreSQL. |
