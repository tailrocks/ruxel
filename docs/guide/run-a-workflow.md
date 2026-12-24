# Run a workflow

This guide shows how to connect to your servers, look at the changes, and make them.
The examples write `ruxel` for the program that you built and assume that the variable `RUXEL_AGENT_BIN` holds the path of [the agent for your servers](../../README.md#the-agent-for-a-server).

```sh
export RUXEL_AGENT_BIN=$PWD/target/x86_64-unknown-linux-musl/release/ruxel-agent
```

## Prepare the connection

Ruxel uses the `ssh` and `sftp` programs of your machine and your SSH configuration.

1. Log in once by hand with `ssh root@192.0.2.11`, compare the host key with the key of the server, and accept it.
2. If your key has a passphrase, load it with `ssh-add`. Ruxel cannot ask for it.
3. If the key is not a default key, give it with `--ssh-key FILE`.

Ruxel stops when it does not know the host key.
`--accept-new-host-key` accepts the key of a server that you have never contacted. It never accepts a key that has changed. Use it only when you trust the network.
`--known-hosts FILE` uses another file of known keys.

Ruxel refuses a connection through a jump host.

On the first connection Ruxel copies the agent to `/var/lib/ruxel/agent/` on the server. It copies the agent again only when the agent has changed.
Nothing keeps running on the server after the run.

## Look before you change

| Command | Connects | Changes the server | Shows |
|---|---|---|---|
| `plan` | No | No | How many operations are selected. Names of hosts and tasks are hidden. |
| `check` | Yes | No, except its own files in `/var/lib/ruxel` and what a `Capture` script does | Which steps would change something. |
| `diff` | Yes | As `check` | The same, and the old and new text for steps that write text. |
| `apply` | Yes | Yes | What changed. |

The commands use [`examples/files.pkl`](../../examples/files.pkl). Put the addresses of your servers into [`examples/inventory.pkl`](../../examples/inventory.pkl) first, or name your own workflow instead.

1. Run `check`:

   ```sh
   ruxel check examples/files.pkl --output human
   ```

2. Read the steps that report a change. To see the text, run `diff`. Each result is JSON, and [jq](https://jqlang.org/) prints the server, the step, and the text with line breaks. The `gsub` replaces control characters, because a file on the server can contain some that change your terminal:

   ```sh
   ruxel diff examples/files.pkl --log-file diff.jsonl
   jq -r 'select(.result.diff | strings) | "\(.host): \(.task)", .result.diff | gsub("[^\\P{C}\\n\\t]"; "?")' diff.jsonl
   ```

   Ruxel refuses a log file that exists, so delete `diff.jsonl` before you repeat the command.

3. Run `apply`:

   ```sh
   ruxel apply examples/files.pkl --output human
   ```

4. Run `apply` again. It must report no change. A step that changes something each time needs `creates`, `onChangeOf`, or `changes = "never"`.

Know these limits of `check` and `diff`:

- They run the script of each `Capture`, as `apply` does, because later steps need its output. Ruxel cannot prevent a script that changes the server, so read the captures of a workflow before you run `check` on it.
- They do not run a `Command`, a `Script`, or a `FetchedScript`. A step without `creates` and `onChangeOf` is reported as a change.
- They do not read secrets. They compare an invented value, so a file with a secret is reported as a change in almost every case.
- They cannot see the effect of an earlier step. When a package is not installed, its service does not exist yet.
- They do not download package lists. On a new server without lists, a package step fails with `is not available`, and the run ends with exit code 8. Run `apt-get update` on the server once, or start with `apply`.
- `diff` prints the complete old text and then the complete new text, not only the lines that differ.

## Select hosts and steps

- `--hosts web-1,web-2` runs only on these hosts.
- `--tags config` runs only the steps with this tag. Set it with `tags { "config" }` on a step or a recipe. It does not run the steps that the tagged step needs. When no step has the tag, the run does nothing and succeeds.
- `--jobs 4` works on at most 4 hosts at a time. The default is 8.

## Read the result

Ruxel prints one JSON object on each line. `--output human` puts the host before each object.
The last line of each host is the summary:

```text
server: {"planned":0,"ok":2,"changed":2,"failed":0,"skipped":0,"rescued":0,"ignored":0}
```

- `ok` counts the operations that ran and did not fail, and `changed` counts those that changed something. In `check` and `diff`, `changed` counts what would change.
- `skipped` counts operations that did not run.
- `planned` counts operations only in `plan`.
- `rescued` and `ignored` stay 0, because the language has no step that uses them.

One step can be more than one operation.
`--log-file FILE` also writes the JSON lines to a new file that only you can read. Ruxel refuses a file that exists.

In a script, read the exit code:

| Code | Meaning |
|---|---|
| 0 | The run succeeded. |
| 1 | Ruxel could not run. Examples are a host in `--hosts` that is not in the workflow, and a `--log-file` that exists. |
| 2 | The command line is wrong. |
| 3 | The run succeeded and there are changes. Only with `--detailed-exitcode`. After `plan`, it means that operations are selected. |
| 4 | The workflow has a mistake. |
| 7 | At least one host could not be reached, or Ruxel refused the connection. |
| 8 | At least one step failed. |

`ruxel check FILE --detailed-exitcode` returns 0 when the servers are as described and 3 when they are not. Use it to watch for changes that someone made by hand. It returns 3 in almost every case for a workflow with a secret in a file, and always for one with a `Command`, `Script`, or `FetchedScript` that has no `creates`, no `onChangeOf`, and no `changes = "never"`.

After a step with a secret, the output hides the names of hosts and steps, also in later runs. [Secrets in output and state](../secret-provenance.md#durable-agent-state) explains why.

## Find out why a connection failed

When a host cannot be reached, Ruxel prints an `unreachable` event with the name of the host and the reason, such as `Host key verification failed` or a missing agent file.
It hides the names and results of the other hosts of this run, because it cannot know whether the missing host has received a secret.

When the reason does not tell you enough, look by hand:

1. Run `ssh -o BatchMode=yes root@192.0.2.11 true`. It must end without a question and without an error. This finds a wrong address, an unknown host key, and a key that needs a passphrase.
2. Run `ssh -G root@192.0.2.11 | grep -E '^(hostname|proxyjump|proxycommand) '`. It must print one line, and the host name in it must be an IP address.
3. Run `sftp root@192.0.2.11` to see that the server accepts file transfers.
4. Check that `--agent` or `RUXEL_AGENT_BIN` names an agent for the architecture of the server.
5. Select one host with `--hosts` and run `check` again.

## Handle a failure

When a step fails on a host, that host runs no later step and no later stage.
The other hosts of the stage continue, and later stages run on them.
Ruxel does not undo the steps that succeeded.

1. Read the message of the failed step.
2. Repair the workflow or the server.
3. Run the same `apply` again. Steps that are already done report no change.

If a service had to restart after a step that changed and a later step failed, the restart did not happen.
On the next run the first step reports no change, so nothing restarts the service. Restart it by hand.

If Ruxel prints `configuration evaluation failed`, run `ruxel config dump FILE` to see the mistake.

## Skip work that is already done

The agent stores the results of some steps on the server in `/var/lib/ruxel`. On the next run it looks at the file, package, or service and skips the step when nothing has changed.
`--no-cache` runs every step in full. After a step with a secret on any host, or when a host cannot be reached, Ruxel also runs every later step of the run in full, on all hosts. [Rules for all steps](../reference/support.md#rules-for-all-steps) states what this means for later runs.

## Remove Ruxel from a server

Delete `/var/lib/ruxel` while no run is active. It holds the agent, the stored results, and the mark that hides the output. What your workflows set up stays as it is.

## Try it without a server

`--local --state-dir DIR` runs the agent on your own machine and changes that machine. Use it only for workflows that write to temporary directories, such as [the first example](../../README.md#first-example).
For everything else, use a virtual machine that you can delete.
