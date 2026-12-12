# Database host readiness, 2026-12-12

**Keep Ansible in control of every database host operation.** Ruxel is a
pre-1.0 [research project](../AGENTS.md). No staging run took place for this
report. The commands below describe evidence to collect after the staging
gate opens. No row authorizes a production rollout.

| Operation | Status | Evidence required |
| --- | --- | --- |
| plan | not verified | `ruxel plan "$wf" "${args[@]}"` selects just four steps on db-staging without contacting it. |
| check | not verified | `ruxel check "$wf" "${args[@]}"` predicts the four changes and leaves the baseline intact. |
| diff | not verified | `ruxel diff "$wf" "${args[@]}"` agrees with check and leaves the baseline intact. Record which steps actually emit a diff. |
| apply | not verified | `ruxel apply "$wf" "${args[@]}"` makes exactly the predicted changes. A second apply reports none. |
| Postgres.pkl Database | not verified | `runuser -u postgres -- psql -XAt -p 5432 -d postgres -c "SELECT pg_get_userbyid(datdba) FROM pg_database WHERE datname = 'ruxel_readiness'"` returns only `postgres`. |
| linux.Sysctl | not verified | `sysctl -n vm.swappiness` gives `10` and `cat /etc/sysctl.d/99-ruxel-readiness.conf` declares the same value once. |
| Storage.pkl Mount | not verified | `findmnt -M /mnt/ruxel-readiness -o UUID,FSTYPE,OPTIONS` shows the scratch UUID, XFS and noatime. `findmnt --fstab -M /mnt/ruxel-readiness -o SOURCE,FSTYPE,OPTIONS` shows one matching entry. |
| Systemd.pkl Service | not verified | `systemctl is-enabled postgresql@16-main` gives `enabled` and `systemctl is-active postgresql@16-main` gives `active`. |

## Prepare a disposable target

Use a fresh, isolated x86-64 Linux VM with systemd, root SSH, PostgreSQL 16
and its client, local peer authentication, sysctl, util-linux and XFS support.
Use synthetic data only. Exclude the VM from other configuration runs.
Choose a dedicated, empty, already formatted XFS volume. Confirm its UUID
with `lsblk -f` and ensure it is unmounted and absent from fstab. Never use
a database volume. The fixture mounts storage separately from PGDATA and
does not exercise partitioning, formatting, LVM or data migration.

Run the last four table commands as root on the VM to capture the baseline.
Require an absent database, swappiness different from 10, no managed sysctl
file or conflicting override, an unused mount point with no fstab entry,
and an **active but disabled** service on port 5432. The previews need a
live database to query. This run exercises service enablement only. Record
missing resources explicitly and stop on any unexpected error.

## Collect evidence

On the controller use Bash, a private directory outside the repository
(`$run`) and controller and agent binaries built from the same revision.
Use `mise run build` and `mise run agent` from the checkout root. Put the
verified SSH host key in `$run/known_hosts` and set `$key` to the staging
identity file. Copy the [fixture](../testdata/workloads/database-readiness.pkl)
once per new run and edit only its address and scratch UUID in the private copy.

```bash
export PATH="$PWD/target/debug:$PATH"
wf="${run:?}/database-readiness.pkl"
cp -n testdata/workloads/database-readiness.pkl "$wf"
args=(--agent "$PWD/target/x86_64-unknown-linux-musl/release/ruxel-agent"
      --known-hosts "$run/known_hosts" --ssh-key "${key:?}" --detailed-exitcode)
```

Run each command separately. Save JSON output, diagnostics and exit status
privately for each invocation, together with the revision and date. Exit 3
means successful selection or change with these flags. Exit 0 means no
change. Stop on any unexpected result.

```bash
ruxel plan "$wf" "${args[@]}"
ruxel check "$wf" "${args[@]}"
ruxel diff "$wf" "${args[@]}"
```

Expect 3 each time on the fresh baseline. Repeat the host probes after
each preview. Stop if managed state changed, a step was skipped, or the
target, UUID or proposed changes differ from the intended fixture.

Only on the authorized disposable VM, initiate the write from the controller.

```bash
ruxel apply "$wf" "${args[@]}"
```

Expect 3 and confirm all four host results in the table. Then require 0
and no changes on each command below, using the same workflow and VM.

```bash
ruxel check "$wf" "${args[@]}"
ruxel diff "$wf" "${args[@]}"
ruxel apply "$wf" "${args[@]}"
```

Repeat the host probes and confirm persistence after a VM reboot. If an
apply was interrupted, inspect state and preview the remaining changes
before retrying. Start a fresh evidence run from a clean VM. Destroy the
disposable VM and scratch volume when finished. Publish only sanitized
results in a new dated report, scoped to the revision and operations
demonstrated. Keep failed, skipped and unsupported operations with Ansible.
