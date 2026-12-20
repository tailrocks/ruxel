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

/// The compiled-in modules sit beneath a virtual directory. A guessed `file:`
/// URI does not reach it.
#[test]
fn served_modules_have_no_guessable_file_path()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let root = TemplateRoot::open(&fixture.root())?;
    for uri in [
        "file:/.ruxel-served/ruxel/engine/Engine.pkl",
        "file:/ruxel/engine/Engine.pkl",
    ] {
        fixture.write(
            "main.pkl",
            &format!("output {{ value = read(\"{uri}\").text }}"),
        )?;
        assert!(root.evaluate(Path::new("main.pkl")).is_err(), "read {uri}");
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
