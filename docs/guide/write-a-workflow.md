# Write a workflow

This guide shows how to describe your servers. Each example is part of a file in [`examples/`](../../examples), and a test evaluates these files.
[Steps](../reference/steps.md) lists every step with its fields.

## Start a file

1. Make a file that ends with `.pkl`.
2. Amend the workflow module in the first line.
3. Give the workflow a name that no other workflow for the same servers has. The agent keeps its records under this name.
4. Import the modules whose steps you use.

```pkl
amends "modulepath:/ruxel/Workflow.pkl"

import "modulepath:/ruxel/Debian.pkl" as debian
import "inventory.pkl"

name = "packages"
```

The steps for files and programs, such as `File` and `Command`, need no import.
The modules `Linux.pkl`, `Debian.pkl`, `Systemd.pkl`, `Storage.pkl`, and `Postgres.pkl` have the other steps.
`Core.pkl` has the functions for secrets.
They are inside the `ruxel` program, so you do not download them.

## List your servers

Put the servers in a file of their own. Other workflows can then use the same list.

```pkl
extends "modulepath:/ruxel/Core.pkl"

web1: Host = new Host { name = "web-1"; address = "192.0.2.11" }
web2: Host = new Host { name = "web-2"; address = "192.0.2.12" }
database: Host = new Host { name = "database"; address = "192.0.2.21" }

web: Listing<Host> = new { web1; web2 }
all: Listing<Host> = new { ...web; database }
```

A group of servers is a `Listing<Host>`. When a server uses another SSH port, add `port = 2222` to its `Host`.

## Add stages and steps

Stages stand in a `stages { … }` block, as in [`examples/packages.pkl`](../../examples/packages.pkl).
A stage runs its steps on its hosts, in the order in which you write them.
The next stage starts when the stage has finished on all its hosts.

```pkl
  new Stage {
    title = "Packages"
    hosts = inventory.all
    steps {
      new debian.AptPackageIndex {}
      new debian.AptPackages { names { "curl"; "git"; "htop" } }
```

`AptPackageIndex` downloads the package lists. Put it before the first package step, because a new server often has no lists.

For one host, write `hosts { inventory.database }`.

## Repeat a step

Use a Pkl `for` generator. Pkl builds the list before Ruxel connects.

```pkl
      for (network in List("198.51.100.0/24", "203.0.113.0/24")) {
        new linux.IptablesRule { chain = "OUTPUT"; destination = network; outInterface = "eth0"; jump = "DROP" }
      }
```

## Give each server its own value

Write one stage for each server with a `for` generator:

```pkl
local class Site {
  host: Host
  role: String
}

local sites = new Listing<Site> {
  new { host = inventory.web1; role = "primary" }
  new { host = inventory.web2; role = "secondary" }
}

stages {
  for (site in sites) {
    new Stage {
      title = "Role of \(site.host.name)"
      hosts { site.host }
```

Do not compare `module.currentHost.name` in an `if` or a `when`. Ruxel fills in the name after Pkl has finished, so the comparison is always false and you get no error.

## Make a step depend on something

- When the condition is known before the run, use a Pkl `when` generator or an `if` expression.
- To run a program only when a file is missing, set `creates`.
- To run a program only after a change, list the step in `onChangeOf`.

The language has no condition that is decided on the server. Write such a decision inside a `Script`.

## Restart a service after a change

1. Give the step that can change a name with `local`.
2. Put the step in the list of steps.
3. Name it in `restartOnChangeOf` or `reloadOnChangeOf` of the service.

```pkl
local site = new File {
  path = "/etc/nginx/conf.d/example.conf"
  content = read("files/nginx-example.conf").text
}
```

```pkl
      site
      new Command { title = "Check the nginx configuration"; run { "nginx"; "-t" }; onChangeOf { site }; changes = "never" }
      new systemd.Service { name = "nginx"; reloadOnChangeOf { site } }
```

The restart or reload happens once, at the end of the stage.
If a step fails before the end of the stage, the restart does not happen.

## Build the content of a file

- Write the text between `"""` lines, and put values in it with `\(…)`.
- Read a file that is beside the workflow with `read("files/name").text`.
- Put the name or the address of the server into the text with `\(module.currentHost.name)` or `\(module.currentHost.address)`. They work only inside the content of a `File`. To show a value of the server in a `Notice`, read it with a `Capture`.

```pkl
        content = """
          listen = 127.0.0.1:8080
          host = \(module.currentHost.name)

          """
```

The empty line before the closing `"""` gives the file a final line break.

## Use a value from the server

A `Capture` runs a script that only reads. A later step of the same stage uses its output.

```pkl
local uuid = new Capture {
  title = "Read the UUID of the filesystem"
  bash = """
    uuid=$(blkid -s UUID -o value /dev/data/files)
    printf 'UUID=%s' "$uuid"
    """
}
```

```pkl
      uuid
      new storage.Mount { src = uuid.stdout(); path = "/srv/data"; opts = "noatime" }
```

The output can stand in the content of a `File`, in the source of a `Mount`, and in a notice. No other field accepts it.

## Use a secret

Keep secrets in [fnox](https://fnox.jdx.dev/) or 1Password. The workflow has only the name of the secret.
Ruxel reads the value during `apply`, with the `fnox` or `op` program on your machine.

The functions are in the module `Core.pkl`, which needs an import:

```pkl
import "modulepath:/ruxel/Core.pkl" as core
```

```pkl
      new File {
        path = "/etc/example-api.env"
        content = "API_TOKEN=\(core.fnox("EXAMPLE_API_TOKEN"))\n"
        mode = "0600"
      }
```

A secret can stand in the content of a `File`, in the `environment` of a program, in a debconf answer, and in the name or password of a PostgreSQL role.
A file with a secret must have the mode `0600` or less.

`fnox` looks for `fnox.toml` in the directory in which you run `ruxel` and in the directories above it, not beside the workflow.
Ruxel hides the reason when it cannot read a secret. Test the secret first with `fnox get EXAMPLE_API_TOKEN` or `op read` in the same directory.

| Function | Value |
|---|---|
| `core.fnox(key)` | A key in fnox. |
| `core.fnoxGenerated(key, format)` | The same. `apply` makes a random value when the key is missing. The formats are `"hex16"`, `"hex32"`, `"base64-32"`, and `"alnum32"`. |
| `core.onePassword(vault, item, field, new core.OnePasswordOptions {})` | A field of a 1Password item. |
| `core.onePasswordReference("op://vault/item/field")` | The same, as a reference. |

## Reuse steps

A recipe is a class of yours that extends `Recipe`. It has fields, and its function `steps()` returns the list of steps. This is the start of one:

```pkl
/// An nginx server that answers on one port.
class WebServer extends Recipe {
  port: Int(isBetween(1, 65535))
  root: String = "/var/www/html"
```

Use it like a step:

```pkl
      new web.WebServer { port = 8080 }
```

The complete files are [`examples/recipes/web-server.pkl`](../../examples/recipes/web-server.pkl) and [`examples/recipe.pkl`](../../examples/recipe.pkl).

## Check the file

Run `ruxel config dump FILE`. It evaluates the file, connects to nothing, and prints the result or the mistake.
The result uses the words of the engine: a stage is a play, and a step becomes one or more tasks.
The result contains the values that you wrote in the file. It contains the names of secrets and not their values.

For your editor, write the modules to a directory and add it to the module path of your Pkl plugin:

```sh
ruxel schema export .ruxel/module-path
```

The `pkl` program reads the same directory with `pkl eval --module-path .ruxel/module-path FILE`.
Export the modules again when you build a newer `ruxel`.

## Use files from another directory

A workflow can read only files in its own directory and below it.

- `--root-dir DIR` permits a directory above it, for example when workflows are in `workflows/` and the inventory is in `inventory/`.
- `--module-path DIR` adds a library. Import its files as `modulepath:/name.pkl`.
- Symbolic links, network addresses, and environment variables are not read.
