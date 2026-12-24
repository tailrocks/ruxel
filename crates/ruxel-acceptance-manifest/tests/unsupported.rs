use std::{fs, os::unix::fs::PermissionsExt, process::Command};
#[test]
fn unsupported_case_fails_without_launching_cli() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    fs::create_dir_all(temp.path().join("testdata/workloads/synthetic"))?;
    fs::write(
        temp.path()
            .join("testdata/workloads/synthetic/expectations.json"),
        include_bytes!("../../../testdata/workloads/synthetic/expectations.json"),
    )?;
    let marker = temp.path().join("launched");
    let stub = temp.path().join("cli");
    fs::write(&stub, format!("#!/bin/sh\ntouch '{}'\n", marker.display()))?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o700))?;
    for name in [
        "storage-ext4",
        "system-surface",
        "become-environment",
        "postgresql-ownership",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_ruxel-acceptance-manifest"))
            .env("RUXEL_POSTGRES_FIXTURE", "isolated")
            .env("RUXEL_BECOME_FIXTURE", "isolated")
            .env("DOCKER_HOST", "tcp://untrusted.invalid:2375")
            .arg("--root")
            .arg(temp.path())
            .arg("--ruxel")
            .arg(&stub)
            .arg("--agent")
            .arg(&stub)
            .args(["--scenario", name])
            .output()?;
        assert!(!result.status.success());
        assert!(!marker.exists());
        assert!(
            String::from_utf8_lossy(&result.stdout).contains(
                if matches!(name, "become-environment" | "postgresql-ownership") {
                    "requires --fixture-image"
                } else {
                    "no reviewed safe local adapter"
                }
            ),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
    Ok(())
}
