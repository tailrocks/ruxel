# Examples

Each file is a complete workflow. A test evaluates all of them on every change.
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
| Your own reusable group of steps | [recipe.pkl](recipe.pkl) and [recipes/web-server.pkl](recipes/web-server.pkl) |

[inventory.pkl](inventory.pkl) has the servers that the other files use.
In [disks.pkl](disks.pkl), the first run of `check` on an empty server fails at the `Capture`, because the filesystem does not exist yet.
