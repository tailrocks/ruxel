# Examples

Each file in the table is a complete workflow, except `recipes/web-server.pkl`, which is a part that `recipe.pkl` uses. A test evaluates all workflows on every change.
The test does not run them on a server. [Support](../docs/reference/support.md) states how each step is tested.

The addresses, names, and disks are invented. Change them before you run a workflow, and start with `ruxel check`.

| To set up | Read |
|---|---|
| A first file, without a server | [hello.pkl](hello.pkl) |
| Packages, and a package that keeps its version | [packages.pkl](packages.pkl) |
| A package from another repository | [package-repository.pkl](package-repository.pkl) |
| Accounts and groups | [users.pkl](users.pkl) |
| Files, directories, links, and single lines | [files.pkl](files.pkl) |
| A web server that reloads after a change | [service.pkl](service.pkl) |
| A program that runs every night | [timer.pkl](timer.pkl) |
| Kernel parameters and the time zone | [kernel.pkl](kernel.pkl) |
| Firewall rules | [firewall.pkl](firewall.pkl) |
| Disks: LVM, XFS, and a mount | [disks.pkl](disks.pkl) |
| PostgreSQL: access rules, a role, a database, and privileges | [postgresql.pkl](postgresql.pkl) |
| Secrets in a file and in the environment of a program | [secrets.pkl](secrets.pkl) |
| A Git repository at one commit | [git.pkl](git.pkl) |
| A different value for each server | [per-server.pkl](per-server.pkl) |
| Your own reusable group of steps | [recipe.pkl](recipe.pkl) and [recipes/web-server.pkl](recipes/web-server.pkl) |

[inventory.pkl](inventory.pkl) has the servers that the other files use.

## Before the first run

On a new server, `check` can fail where `apply` works, because `check` does not install anything.
[disks.pkl](disks.pkl) and [postgresql.pkl](postgresql.pkl) fail in this way: the LVM programs and PostgreSQL are not there yet. [firewall.pkl](firewall.pkl) fails when `iptables` is not installed.

Some files need something that they do not make:

- [firewall.pkl](firewall.pkl) assumes that the network interface is `eth0`. A wrong firewall rule can lock you out. Keep a second way into the server.
- [postgresql.pkl](postgresql.pkl) is for Debian 13, which has PostgreSQL 17.
- [secrets.pkl](secrets.pkl) runs `/usr/local/bin/example-register`, which is an invented program.
- [package-repository.pkl](package-repository.pkl) needs the address and the key of a real repository.
- [disks.pkl](disks.pkl) erases nothing, but it takes the two disks that you name.
