# Rootless restart acceptance

This runner tests the restart-actions fixture without root. The real `ruxel` and
`ruxel-agent` run with `--local --synthetic-secrets` and a private state
directory. The restart script does nothing and touches no system service.
`mise run acceptance-local` does not run this crate.

The runner checks the SHA-256 of the fixture first. Then it makes a temporary
copy, removes the one `owner = "root"; group = "root"` pair, and puts in a
temporary payload path. It refuses to run as root.

It checks these phases:

- The first apply and the second apply report 36 restart results in order. The
  copied script changes only in the first. The restart commands run again on
  purpose, so the second run is not free of changes.
- After a change to the script by hand, `check` and `diff` change no fixture
  file outside the agent state.
- The next apply restores the script and reports the copy as changed.

It does not test file ownership by root, privilege escalation, or the restart of
a real service.

```sh
cargo test --locked -p ruxel-acceptance-restart-rootless
cargo run --locked -p ruxel-acceptance-restart-rootless -- \
  --root /absolute/repo --ruxel /absolute/ruxel --agent /absolute/ruxel-agent
```

The payload path must be absolute and can contain only ASCII letters, digits,
and `/_.-`. The runner stops every process that it started, also after a timeout.
