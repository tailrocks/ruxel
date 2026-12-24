# Why Pkl

[Pkl](https://pkl-lang.org) is a configuration language with types, functions, and classes.
Ruxel uses it so that a mistake stops the run on your machine and not on a server.
This page shows the problems of YAML that Pkl solves, and what Pkl in Ruxel cannot do.

## A wrong field name

Many tools read YAML keys that they do not know and ignore them, or report them only when the task runs.

```yaml
- path: /etc/example.conf
  contents: "listen = 8080"
```

In Pkl, each step is a class with fixed fields. This step fails at evaluation because `File` has no field `contents`:

```text
new File { path = "/etc/example.conf"; contents = "listen = 8080" }
```

## Values that change their type

YAML decides the type of a value from its spelling. In YAML 1.1, which Ansible reads, these values are not text:

```yaml
version: 1.10    # the number 1.1
country: no      # the boolean false
mode: 0644       # the number 420
```

In Pkl, text always has quotes, and the class states the type. A number for `mode` is an error:

```text
new File { path = "/etc/example.conf"; content = "a"; mode = 0644 }
```

A type can also have a condition. `Host.port` accepts only 1 to 65535, and `Host.address` accepts only an IP address.

## References by name

In a playbook, a task names its handler as text. When someone renames the handler, only a run or a linter finds the mistake.

```yaml
- copy: { src: nginx.conf, dest: /etc/nginx/nginx.conf }
  notify: restart nginx
```

In Ruxel, the service names the step itself. A name that does not exist is an error, and so is a step that is not in the stage or comes later:

```text
site
new systemd.Service { name = "nginx"; restartOnChangeOf { site } }
```

## Templates inside text

A YAML file with templates has two languages. The template produces text, and a value with a quote or a line break can change the structure of the YAML.
Pkl has one language. `"port = \(port)"` puts a value into a string, and it stays a string.

## Reuse

YAML has anchors, and Ansible adds roles whose variables have no declared types by default.
A Ruxel recipe is a class. Its fields have types, defaults, and documentation, and your editor can complete them. [Reuse steps](guide/write-a-workflow.md#reuse-steps) shows one.

## What it costs

- You learn another language. Pkl is less known than YAML, and fewer tools read it.
- The workflow is evaluated before the first connection, so it cannot decide with a value from a server. [`Capture`](reference/steps.md#capture) covers some of these cases.
- An error can name a line in the modules of Ruxel, or no line at all.
- The name and the address of the server on which a step runs are not known to Pkl. [Give each server its own value](guide/write-a-workflow.md#give-each-server-its-own-value) shows the way around this.

## Limits of Pkl in Ruxel

Ruxel contains its own evaluator. You do not install the `pkl` program.
The evaluator is [pklr](https://github.com/jdx/pklr), a Pkl implementation in Rust, with two small changes.
It differs from the official program in these points:

- It reads files only below the root directory and in the directories of `--module-path`.
- It refuses imports from `https:` and `package:` addresses.
- It refuses `import*` and `read*`, which take many files at once.
- It refuses `read("env:…")`, so an environment variable cannot change a workflow. The same workflow with the same input files gives the same result.
- It has faults that the official program does not have. [Pkl authoring and pklr](design/pkl-authoring-and-pklr.md) lists them with the rules that avoid them.
- Ruxel refuses some names, such as `matches` and `contains`, for your own functions and properties. The message names the word.

A test evaluates many workflows with both evaluators and compares the results.
