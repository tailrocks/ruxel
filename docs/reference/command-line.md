# Command line

`FILE` is a workflow. `ruxel COMMAND --help` prints the options of a command. `ruxel --version` prints the version.

## Commands

| Command | Purpose |
|---|---|
| `ruxel plan FILE` | Counts the selected operations. |
| `ruxel check FILE` | Reports what would change. |
| `ruxel diff FILE` | Reports what would change, with text. |
| `ruxel apply FILE` | Makes the changes. |
| `ruxel config dump FILE` | Prints the evaluated configuration. |
| `ruxel schema export DIR` | Writes the Pkl modules to `DIR/ruxel/`. |

## Options of `config dump`, `plan`, `check`, `diff`, and `apply`

| Option | Default | Meaning |
|---|---|---|
| `--module-path DIR[:DIR]` | none | Directories for `modulepath:` imports. |
| `--root-dir DIR` | directory of `FILE` | Directory whose files the workflow can read. |

## Options of `plan`, `check`, `diff`, and `apply`

| Option | Default | Meaning |
|---|---|---|
| `--agent FILE` | `ruxel-agent` | The agent for the servers. The variable `RUXEL_AGENT_BIN` sets it too. |
| `--hosts NAME,NAME` | all | Hosts to run on. |
| `--tags TAG,TAG` | all | Steps to run. |
| `--jobs N` | 8 | Hosts at the same time, 1 to 128. |
| `--ssh-key FILE` | from your SSH configuration | Private key. The variable `RUXEL_SSH_KEY` sets it too. |
| `--known-hosts FILE` | from your SSH configuration | File of known host keys. |
| `--accept-new-host-key` | off | Accepts the key of a server that is not in the file. |
| `--output json` or `--output human` | `json` | Format of the output. |
| `--log-file FILE` | none | Writes JSON lines to a new private file. |
| `--detailed-exitcode` | off | Returns 3 when there are changes. With `plan`, returns 3 when any operation is selected. |
| `--no-cache` | off | Runs every step in full. |
| `--synthetic-secrets` | off | Uses invented secrets in `apply`. For tests of Ruxel. |
| `--local` | off | Runs the agent on this machine. Requires `--state-dir`. |
| `--state-dir DIR` | none | State of the agent for `--local`. |
| `--local-agent FILE` | none | Agent for steps that run on your own machine. Requires `--controller-state-dir`. |
| `--controller-state-dir DIR` | none | State of that agent. |

## Exit codes

[Read the result](../guide/run-a-workflow.md#read-the-result) lists them.
