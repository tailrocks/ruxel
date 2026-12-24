# Ruxel

Ruxel sets up Linux servers from typed [Pkl](https://pkl-lang.org/) files.
You describe the packages, files, users, services, disks, and databases that a server must have, and Ruxel connects over SSH and changes only what differs.
It is one command on your machine and one small agent on the server, both written in Rust, and the server needs no Python.

> [!WARNING]
> Ruxel is a research project before version 1.0. It is not ready for production.
> Any commit can change the language, the command line, or the behavior, with no compatibility period.
> Try it on servers that you can delete.

## When to use it

Ruxel fits when all of these are true:

- Your servers run Debian, Ubuntu, or another distribution with `apt` and systemd.
- You can log in over SSH as `root`.
- You want mistakes in a configuration to fail before a connection is made. Examples are a wrong field name, an invalid address, or two steps that want different content in one file.
- You accept a young tool, and you test on disposable machines first.

Use something else when one of these is true:

- You need a stable tool for production today. [Ansible](https://docs.ansible.com/) is mature and has thousands of modules.
- Your servers use `dnf`, `pacman`, or `apk`, or they run Windows. Ruxel has no steps for these systems.
- You reach your servers through a jump host. Ruxel refuses proxied connections.
- You log in as a normal user and become `root` with `sudo`. Ruxel does not use `sudo`.

The page on [known limits](docs/known-limits.md) has the complete list.

## First example

This workflow makes one directory and one file. It is [`examples/hello.pkl`](examples/hello.pkl) in this repository.

```pkl
amends "modulepath:/ruxel/Workflow.pkl"

name = "hello"

local server = new Host { name = "server"; address = "192.0.2.10" }

stages {
  new Stage {
    title = "Say hello"
    hosts { server }
    steps {
      new Directory { path = "/tmp/ruxel-hello" }
      new File {
        path = "/tmp/ruxel-hello/hello.txt"
        content = "Hello from Ruxel\n"
      }
    }
  }
}
```

A workflow has stages, a stage has hosts and steps, and a step says how one thing must be.

[Build the two programs](#get-the-programs), then run the example on your own machine.
With `--local`, Ruxel starts the agent as a local process. It makes no SSH connection, so the address in the file is not used.

> [!CAUTION]
> `--local` changes the machine on which you run it. This example writes only below `/tmp`.

1. See what would change:

   ```sh
   target/release/ruxel check examples/hello.pkl \
     --local --agent target/release/ruxel-agent \
     --state-dir /tmp/ruxel-state --output human
   ```

2. Make the change:

   ```sh
   target/release/ruxel apply examples/hello.pkl \
     --local --agent target/release/ruxel-agent \
     --state-dir /tmp/ruxel-state --output human
   ```

   The last line is the summary of the host. It reports two changes:

   ```text
   server: {"planned":0,"ok":2,"changed":2,"failed":0,"skipped":0,"rescued":0,"ignored":0}
   ```

3. Run the command from step 2 again. The summary now says `"changed":0`, because the directory and the file are already as described.

To remove the example, delete `/tmp/ruxel-hello` and `/tmp/ruxel-state`.

To use a real server, put its IP address in `address`, build [the agent for Linux](#the-agent-for-a-server), and leave out `--local` and `--state-dir`:

```sh
target/release/ruxel check examples/hello.pkl \
  --agent target/x86_64-unknown-linux-musl/release/ruxel-agent --output human
```

Before the first run, log in once with `ssh root@ADDRESS`, compare the host key, and accept it. Ruxel refuses an unknown host key unless you give `--accept-new-host-key`.
When `check` reports what you expect, run the same command with `apply`.

## Get the programs

No published build runs the workflows in this documentation.
The only download is the [`preview` release](https://github.com/tailrocks/ruxel/releases/tag/preview) of August 2026.
It is older than the Pkl language, reads a different kind of file, and has no agent in its archives.
Build from source instead.

You need Git, a C compiler, and [rustup](https://rustup.rs/). The file `rust-toolchain.toml` selects the Rust version, and rustup installs it.
On Debian or Ubuntu, install these packages first. The agent compiles a C library, `libblkid`, on Linux.

```sh
sudo apt install build-essential pkgconf libclang-dev curl ca-certificates xz-utils git
```

Then build:

```sh
git clone https://github.com/tailrocks/ruxel.git
cd ruxel
cargo build --release --locked -p ruxel -p ruxel-agent
```

The programs are `target/release/ruxel` and `target/release/ruxel-agent`.

### The agent for a server

Ruxel copies the agent to each server, so the agent must match the system of the server and not the system of your machine.
The repository has a build for x86-64 Linux that needs no shared libraries. It needs [mise](https://mise.jdx.dev/) 2026.11.1 or later, a running Docker, and `pkg-config`. On macOS it also needs the Xcode Command Line Tools.
Run these commands in the repository:

```sh
mise run install
mise run agent
```

The result is `target/x86_64-unknown-linux-musl/release/ruxel-agent`.
[Building the agent](docs/building-libblkid.md) explains what this build does.

## Commands

| Command | What it does |
|---|---|
| `ruxel plan FILE` | Counts the selected operations. It does not connect. |
| `ruxel check FILE` | Connects and reports what would change. |
| `ruxel diff FILE` | Does the same as `check` and shows the change in the content of files where it can. |
| `ruxel apply FILE` | Makes the changes. |
| `ruxel config dump FILE` | Prints the evaluated configuration, or the complete error message when the file has a mistake. |
| `ruxel schema export DIR` | Writes the Pkl modules of this build for your editor and the `pkl` program. |

In `check` and `diff` no step makes its change. Two things still happen on the server:

- Ruxel stores its agent and a few files of its own in `/var/lib/ruxel`.
- A `Capture` step runs its script, because later steps need the output. Write captures that only read.

[Command line](docs/reference/command-line.md) lists all options.

## Documentation

To use Ruxel:

- [Write a workflow](docs/guide/write-a-workflow.md): servers, stages, steps, conditions, templates, secrets, and recipes
- [Run a workflow](docs/guide/run-a-workflow.md): SSH, check, diff, apply, exit codes, and failures
- [Examples](examples/README.md): complete workflows for packages, users, files, services, firewall, disks, and PostgreSQL

To look something up:

- [Steps](docs/reference/steps.md): every step and field
- [Support](docs/reference/support.md): what `check` and `diff` do for each step, and how it is tested
- [Command line](docs/reference/command-line.md)
- [Known limits](docs/known-limits.md)
- [Secrets in output and state](docs/secret-provenance.md)
- [Changelog](CHANGELOG.md)

To understand the design:

- [Moving from Ansible](docs/design/ansible-migration.md)
- [Architecture](docs/ARCHITECTURE.md) and [execution model](docs/design/execution-model.md)
- [Workflow language](docs/design/workflow-language.md)
- [Idempotency and verification](docs/design/idempotency-and-verification.md)
- [Pkl rules for this project](docs/design/pkl-authoring-and-pklr.md)

## State of the project

The steps in these modules work on Debian and Ubuntu as far as their tests go.
Most tests run the agent against temporary files and against stand-ins for system programs such as `apt-get`. A few start a real server program in a container.
A step in the language is not a promise that it was tried on your system.

## Work on Ruxel

```sh
mise run install
mise run build
mise run check
```

`mise run check` runs the formatter, the lints, all tests, and the acceptance suite `mise run acceptance-local`.
The suite starts real agents on temporary files on your machine.
Install the Git hooks with `mise exec -- hk install --mise`.
Never put real host names, addresses, or secrets in this repository. It is public.

## License

[Apache-2.0](LICENSE)
