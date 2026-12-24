#[path = "deployment_fixture.rs"]
mod fixture;
use fixture::Fixture;
use std::os::unix::fs::{PermissionsExt, symlink};

#[tokio::test]
async fn concurrent_connections_share_fresh_cache_safely() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let (first, second) = tokio::time::timeout(std::time::Duration::from_secs(15), async {
        tokio::join!(fixture.connect(), fixture.connect())
    })
    .await?;
    let (first, _) = first?;
    let (second, _) = second?;
    first.shutdown(false).await?;
    second.shutdown(false).await?;
    let calls = fixture.calls()?;
    for (position, event) in calls
        .iter()
        .enumerate()
        .filter(|(_, event)| event[0] == "rename")
    {
        let temporary = event[1].as_str().unwrap();
        assert!(calls[..position].iter().any(|call| {
            call[0] == "ssh"
                && call[1].as_array().is_some_and(|args| {
                    args.windows(3).any(|window| {
                        window[0] == "chmod" && window[1] == "755" && window[2] == temporary
                    })
                })
        }));
    }
    Ok(())
}

#[tokio::test]
async fn guarded_upload_verifies_before_executable_launch_and_repairs_cache() -> anyhow::Result<()>
{
    tokio::time::timeout(std::time::Duration::from_secs(15), exercise()).await??;
    Ok(())
}
async fn exercise() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let (connection, facts) = fixture.connect().await?;
    assert!(connection.uploaded_agent);
    assert_eq!(facts.facts.hostname, "synthetic-agent");
    connection.shutdown(false).await?;
    let uploaded = fixture.verify_first_upload()?;
    let cache = fixture.root.join("remote/var/lib/ruxel/agent");
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o755))?;
    let (connection, _) = fixture.connect().await?;
    assert!(!connection.uploaded_agent);
    connection.shutdown(false).await?;
    assert_eq!(
        std::fs::metadata(&cache)?.permissions().mode() & 0o777,
        0o700
    );
    std::fs::write(&uploaded, b"corrupt cached bytes")?;
    let (connection, _) = fixture.connect().await?;
    assert!(connection.uploaded_agent);
    connection.shutdown(false).await?;
    std::fs::write(fixture.root.join("mismatch"), b"synthetic hash mismatch")?;
    assert!(
        fixture
            .connect()
            .await
            .unwrap_err()
            .to_string()
            .contains("content verification")
    );
    let calls = fixture.calls()?;
    assert_eq!(calls.iter().filter(|event| event[0] == "launch").count(), 3);
    let uploads: std::collections::BTreeSet<_> = calls
        .iter()
        .filter(|event| event[0] == "open")
        .map(|event| event[1].as_str().unwrap())
        .collect();
    assert_eq!(uploads.len(), 3);
    assert!(uploads.iter().all(|path| path.contains(".tmp-")));
    let unrelated = fixture.root.join("unrelated");
    std::fs::create_dir(&unrelated)?;
    std::fs::set_permissions(&unrelated, std::fs::Permissions::from_mode(0o755))?;
    std::fs::remove_dir_all(&cache)?;
    symlink(&unrelated, &cache)?;
    assert!(
        fixture
            .connect()
            .await
            .unwrap_err()
            .to_string()
            .contains("symlink")
    );
    assert_eq!(
        std::fs::metadata(&unrelated)?.permissions().mode() & 0o777,
        0o755
    );
    assert!(std::fs::read_dir(&unrelated)?.next().is_none());
    std::fs::remove_file(&cache)?;
    std::fs::remove_dir(cache.parent().unwrap())?;
    symlink(&unrelated, cache.parent().unwrap())?;
    assert!(
        fixture
            .connect()
            .await
            .unwrap_err()
            .to_string()
            .contains("symlink")
    );
    assert_eq!(
        std::fs::metadata(&unrelated)?.permissions().mode() & 0o777,
        0o755
    );
    assert!(std::fs::read_dir(unrelated)?.next().is_none());
    Ok(())
}

#[tokio::test]
async fn failed_upload_and_cleanup_are_both_reported_without_launch() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    std::fs::write(fixture.root.join("sftp-fail"), b"synthetic write refusal")?;
    std::fs::write(
        fixture.root.join("cleanup-fail"),
        b"synthetic cleanup refusal",
    )?;
    let error = tokio::time::timeout(std::time::Duration::from_secs(15), fixture.connect())
        .await?
        .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("cleanup failed") && message.contains("23"));
    assert!(message.contains("sftp write agent"));
    assert!(!fixture.calls()?.iter().any(|event| event[0] == "launch"));
    Ok(())
}

#[tokio::test]
async fn a_refused_login_reports_the_reason_of_ssh() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    std::fs::write(
        fixture.root.join("login-fail"),
        "Host key verification failed.",
    )?;
    let error = tokio::time::timeout(std::time::Duration::from_secs(15), fixture.connect())
        .await?
        .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "cannot log in with ssh: Host key verification failed."
    );
    Ok(())
}

#[path = "deployment_trust.rs"]
mod trust;

#[tokio::test]
async fn controller_refuses_agent_with_previous_protocol_version() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let ack = ruxel_proto::v1::Event {
        msg: Some(ruxel_proto::v1::event::Msg::HelloAck(
            ruxel_proto::v1::HelloAck {
                proto_version: 1,
                ..Default::default()
            },
        )),
    };
    std::fs::write(
        fixture.root.join("ack"),
        ruxel_proto::frame::encode_frame(&ack),
    )?;
    let error = tokio::time::timeout(std::time::Duration::from_secs(15), fixture.connect())
        .await?
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("agent speaks proto v1, controller v4")
    );
    Ok(())
}

#[path = "deployment_sensitivity.rs"]
mod sensitivity;

async fn refused_before_contact(hostname: &str, reason: &str) -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    std::fs::write(fixture.root.join("hostname"), hostname)?;
    let error = fixture.connect().await.unwrap_err().to_string();
    assert!(error.contains(reason), "{error}");
    let calls = fixture.calls()?;
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        calls[0][1]
            .as_array()
            .unwrap()
            .iter()
            .any(|arg| arg == "-G")
    );
    Ok(())
}

#[tokio::test]
async fn denied_address_is_refused_before_upload() -> anyhow::Result<()> {
    refused_before_contact("192.0.2.66", "deny 192.0.2.66/32").await?;
    refused_before_contact("::ffff:192.0.2.66", "deny 192.0.2.66/32").await
}

#[tokio::test]
async fn non_literal_hostname_is_refused_before_upload() -> anyhow::Result<()> {
    refused_before_contact("fixture.invalid", "is not a literal IP address").await
}

#[tokio::test]
async fn allowed_address_is_resolved_before_upload() -> anyhow::Result<()> {
    allowed_address_is_pinned("192.0.2.67").await?;
    // The fixture asserts the scope reaches SSH as a literal (%% escaped).
    allowed_address_is_pinned("fe80::1%eth0").await
}

async fn allowed_address_is_pinned(hostname: &str) -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    std::fs::write(fixture.root.join("hostname"), hostname)?;
    let (connection, _) = fixture.connect().await?;
    connection.shutdown(false).await?;
    let calls = fixture.calls()?;
    assert!(
        calls[0][1]
            .as_array()
            .unwrap()
            .iter()
            .any(|arg| arg == "-G")
    );
    assert!(calls.iter().any(|event| event[0] == "launch"));
    Ok(())
}

#[tokio::test]
async fn stalled_admission_is_bounded() -> anyhow::Result<()> {
    let started = std::time::Instant::now();
    let fixture = Fixture::new()?;
    std::fs::write(fixture.root.join("slow"), b"")?;
    let error = fixture.connect().await.unwrap_err().to_string();
    assert!(error.contains("ssh -G timed out"), "{error}");
    assert!(!fixture.calls()?.iter().any(|event| event[0] != "ssh"));
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    let helper = std::fs::read_to_string(fixture.root.join("helper"))?;
    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", helper.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while alive() && std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(!alive(), "probe helper outlived the timeout");
    Ok(())
}
