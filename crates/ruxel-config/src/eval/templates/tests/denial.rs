use super::*;

#[test]
fn missing_inheritance_is_an_error() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let root = TemplateRoot::open(&fixture.root())?;
    for verb in ["amends", "extends"] {
        fixture.write(
            "main.pkl",
            &format!("{verb} \"missing.pkl\"\noutput {{ value = \"otherwise valid\" }}"),
        )?;
        assert!(
            root.evaluate(Path::new("main.pkl")).is_err(),
            "accepted {verb}"
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinked_intermediate_inheritance_is_an_error()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    std::fs::write(
        fixture.0.join("base.pkl"),
        "open module base\nvalue = \"outside\"",
    )?;
    std::os::unix::fs::symlink(&fixture.0, fixture.root().join("linked"))?;
    let root = TemplateRoot::open(&fixture.root())?;
    for verb in ["amends", "extends"] {
        fixture.write(
            "main.pkl",
            &format!("{verb} \"linked/base.pkl\"\noutput {{ value = \"otherwise valid\" }}"),
        )?;
        assert!(
            root.evaluate(Path::new("main.pkl")).is_err(),
            "accepted {verb}"
        );
    }
    Ok(())
}

/// A refused read fails the evaluation even when Pkl code catches the error:
/// during evaluation, and during rendering, where a converter runs.
#[cfg(unix)]
#[test]
fn pkl_cannot_catch_and_hide_a_refused_read() -> std::result::Result<(), Box<dyn std::error::Error>>
{
    let fixture = Fixture::new()?;
    std::fs::write(fixture.0.join("outside.pkl"), "value = \"outside\"")?;
    std::os::unix::fs::symlink(
        fixture.0.join("outside.pkl"),
        fixture.root().join("link.pkl"),
    )?;
    let root = TemplateRoot::open(&fixture.root())?;
    for read in [
        r#"import("link.pkl").value"#,
        r#"read("link.pkl").text"#,
        r#"read("file:/etc/hosts").text"#,
    ] {
        for source in [
            format!(
                "import \"pkl:test\" as test\noutput {{ value = test.catchOrNull(() -> {read}) ?? \"fallback\" }}"
            ),
            format!(
                "import \"pkl:test\" as test\noutput {{\n  value = \"visible\"\n  renderer = new JsonRenderer {{\n    converters {{ [String] = (s) -> test.catchOrNull(() -> {read}) ?? s }}\n  }}\n}}"
            ),
        ] {
            fixture.write("main.pkl", &source)?;
            let result = root.evaluate(Path::new("main.pkl"));
            assert!(
                result
                    .as_ref()
                    .is_err_and(|error| error.to_string().contains("Refusing to read")),
                "accepted {source}: {result:?}"
            );
        }
    }
    Ok(())
}

/// Set in the child process that only reports its served root.
const REPORT_SERVED_ROOT: &str = "RUXEL_TEST_REPORT_SERVED_ROOT";

/// The served root of another process of this binary.
fn served_root_of_another_process() -> std::result::Result<String, Box<dyn std::error::Error>> {
    let (_, module) = module_path!().split_once("::").ok_or("no crate name")?;
    let output = std::process::Command::new(std::env::current_exe()?)
        .arg("--exact")
        .arg(format!(
            "{module}::served_modules_have_no_guessable_file_path"
        ))
        .arg("--nocapture")
        .env(REPORT_SERVED_ROOT, "1")
        .output()?;
    let stdout = String::from_utf8(output.stdout)?;
    let (_, rest) = stdout
        .split_once("served-root=")
        .ok_or_else(|| format!("the child reported no served root: {stdout}"))?;
    Ok(rest
        .lines()
        .next()
        .ok_or("an empty served root")?
        .to_owned())
}

/// The compiled-in modules sit beneath a virtual directory. A `file:` URI
/// reaches them only through its exact name, which no other process shares,
/// so a configuration cannot guess it.
#[test]
fn served_modules_have_no_guessable_file_path()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let own = super::super::super::SERVED_ROOT.display().to_string();
    if std::env::var_os(REPORT_SERVED_ROOT).is_some() {
        println!("served-root={own}");
        return Ok(());
    }
    let fixture = Fixture::new()?;
    let root = TemplateRoot::open(&fixture.root())?;
    let read = |directory: &str| -> std::io::Result<_> {
        fixture.write(
            "main.pkl",
            &format!(
                "output {{ value = read(\"file:{directory}/ruxel/engine/Engine.pkl\").text }}"
            ),
        )?;
        Ok(root.evaluate(Path::new("main.pkl")))
    };
    // The URI form does reach the module, under this process's own name.
    assert!(read(&own)?.is_ok(), "read beneath {own}");
    let other = served_root_of_another_process()?;
    for directory in [other.as_str(), "/.ruxel-served", ""] {
        assert!(read(directory)?.is_err(), "read beneath {directory:?}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn racing_dependency_symlinks_never_supply_outside_source()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    use std::sync::{Arc, atomic::AtomicBool};
    let fixture = Fixture::new()?;
    fixture.write("dependency.pkl", "value = \"inside\"")?;
    fixture.write(
        "main.pkl",
        "import \"dependency.pkl\" as dep\noutput { value = dep.value }",
    )?;
    let outside = fixture.0.join("outside.pkl");
    std::fs::write(&outside, "value = \"outside\"")?;
    let root = TemplateRoot::open(&fixture.root())?;
    assert_eq!(root.evaluate(Path::new("main.pkl"))?, json!("inside"));
    let stop = Arc::new(AtomicBool::new(false));
    let writer_stop = Arc::clone(&stop);
    let dependency = fixture.root().join("dependency.pkl");
    let held = fixture.root().join("held.pkl");
    let writer = std::thread::spawn(move || {
        while !writer_stop.load(Ordering::Relaxed) {
            if std::fs::rename(&dependency, &held).is_ok() {
                drop(std::os::unix::fs::symlink(&outside, &dependency));
                drop(std::fs::remove_file(&dependency));
                drop(std::fs::rename(&held, &dependency));
            }
        }
    });
    let results = (0..100)
        .map(|_| root.evaluate(Path::new("main.pkl")))
        .collect::<Vec<_>>();
    stop.store(true, Ordering::Relaxed);
    assert!(writer.join().is_ok());
    for value in results.into_iter().flatten() {
        assert_eq!(value, json!("inside"));
    }
    Ok(())
}
