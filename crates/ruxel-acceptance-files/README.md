# Local file acceptance

Standalone Rust port of the local file lifecycle and native template source checks.
It invokes the supplied Ruxel CLI and agent in local mode with disposable temporary
paths; it does not use a server. Run from the repository root after building both:

```sh
cargo test --locked -p ruxel-acceptance-files
cargo run --locked -p ruxel-acceptance-files -- \
  --ruxel target/debug/ruxel --agent target/debug/ruxel-agent \
  --asset testdata/workloads/synthetic/assets/template.pkl
```

The fixture checks fresh application, idempotence, drift repair, and check/diff
nonmutation. It also checks source and scope changes against a pinned template.
No case needs root. `mise run acceptance-local` runs both commands.
