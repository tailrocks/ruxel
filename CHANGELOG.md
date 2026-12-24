# Changelog

This file lists the changes that you can notice when you use Ruxel. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

No version is released. The `preview` download of August 2026 is older than
everything below.

## [Unreleased]

### Added

- A typed workflow language. A workflow amends `modulepath:/ruxel/Workflow.pkl`
  and lists stages of steps. Evaluation refuses two steps that want different
  states for one thing, and a reaction to a step that is not there.
- Steps for files: `File`, `Directory`, `Symlink`, `Absent`, `EnsureLine`, and
  `ReplaceLine`. `Absent` never removes a system directory such as `/etc`.
- Steps for programs: `Command`, `Script`, `Capture`, and `FetchedScript`.
- Steps for Debian packages: `AptPackages` with version pins and holds,
  `AptPackageIndex`, `AptSystemUpgrade`, `AptRepository`, `AptPreference`, and
  `DebconfEntry`. One stage can add a repository, refresh the index, and install
  from it.
- Steps for Linux: `User`, `Group`, `Sysctl`, `Timezone`, `GitCheckout`,
  `GitBranch`, and `IptablesRule`.
- Steps for systemd: `Service` and `SystemdTimer`. A service can restart or
  reload when a listed step changes.
- Steps for storage: `VolumeGroup`, `LogicalVolume`, `Filesystem`, and `Mount`.
- Steps for PostgreSQL: `Role`, `Database`, `Schema`, `Privilege`, `PgHbaFile`,
  and `PendingRestartNotice`.
- Secrets from fnox and 1Password. A secret can stand only in the content of a
  file, in the environment of a command, in a debconf answer, or in the name
  or password of a PostgreSQL role. `fnoxGenerated` creates a missing secret during `apply`,
  and `FetchSecret` stores a file of a host in fnox.
- Output hides secret values, their base64, hexadecimal, and URL-encoded forms,
  and each line of 6 bytes or more of a secret with several lines.
- The commands `plan`, `check`, `diff`, `apply`, `config dump`, and
  `schema export`.
- `--module-path` serves your own Pkl libraries, and `--root-dir` widens the
  directory that a configuration can read.

### Changed

- Configuration is written in Pkl. YAML and INI files are no longer read.
- The language has new names: `linux.LoginShell` is `linux.User`,
  `debian.Packages` is `debian.AptPackages`, its field `upgrade` is `latest`, and
  `debian.PackageIndex` is `debian.AptPackageIndex`.
- The engine schema is `modulepath:/ruxel/engine/Engine.pkl`. Change the import
  if you use it directly.
- A workflow must have a `name`. The agent keeps its cached results under it.
- `plan`, `check`, and `diff` never read a secret store. They cannot show that a
  secret has changed.
- A configuration can read only files below its root directory and the module
  path. Symbolic links, network imports, and `import*` and `read*` are refused.
- A configuration cannot declare a name that a check of the schema calls, such as
  `matches` or `contains`.
- Write `new Listing { … }` where a function takes a listing. A plain
  `new { … }` is refused there.
- `linux.User` creates a missing account.
- A boot delay or repeat interval of a timer must be a whole number of
  milliseconds.
- A command or script makes the agent read the package and service state again, so
  a later step does not trust an old answer.

### Fixed

- When Ruxel cannot connect to a host, the output names the host and the reason,
  such as an unknown host key or a missing agent file.
- `VolumeGroup` fails when an existing group lacks a listed disk. It added the
  disk before, although the step promises never to extend a group.
- A service that is an instance of a template, such as `postgresql@16-main`, no
  longer reports a change on every run.
- A `linux.Sysctl` step no longer starts a new file with a blank line.
- `check` no longer reports that an account or group can be created or removed
  when `useradd` or `groupdel` would refuse it.
- A file is replaced through its open parent directory. Another program can no
  longer redirect the write by renaming that directory.
- A command with `creates` reports a pending change in `check` when the path is
  missing.
- An `op://` reference accepts a dot in a label.
- A fnox secret with `as_file = true` gives the content of the file and not its
  path.
- `Absent` with `recursive` no longer fails validation.

### Removed

- The reader for Ansible playbooks and inventories.
