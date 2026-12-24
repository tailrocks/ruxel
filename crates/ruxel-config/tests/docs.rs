//! Keeps the documentation true: each example evaluates, a workflow that the
//! README quotes has the text of its file, and each relative inline link leads
//! to a file and a heading that exist.

use std::path::{Path, PathBuf};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn root() -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).to_path_buf()
}

fn collect(directory: &Path, extension: &str, files: &mut Vec<PathBuf>) -> Result {
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, extension, files)?;
        } else if path.extension().is_some_and(|found| found == extension) {
            files.push(path);
        }
    }
    files.sort();
    Ok(())
}

/// The README, the changelog, every page below `docs` and the READMEs of the
/// crates and tests.
fn pages() -> Result<Vec<PathBuf>> {
    let mut files = vec![root().join("README.md"), root().join("CHANGELOG.md")];
    for directory in ["docs", "crates", "tests"] {
        collect(&root().join(directory), "md", &mut files)?;
    }
    Ok(files)
}

fn examples() -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect(&root().join("examples"), "pkl", &mut files)?;
    assert!(!files.is_empty(), "no examples");
    Ok(files)
}

/// The lines of a page outside its fenced code blocks.
fn prose(text: &str) -> Vec<&str> {
    let mut fenced = false;
    text.lines()
        .filter(|line| {
            let fence = line.trim_start().starts_with("```");
            fenced ^= fence;
            !fenced && !fence
        })
        .collect()
}

/// The anchor GitHub gives a heading.
fn anchor(heading: &str) -> String {
    heading
        .trim_start_matches('#')
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|letter| match letter {
            ' ' => Some('-'),
            '-' | '_' => Some(letter),
            _ if letter.is_alphanumeric() => Some(letter),
            _ => None,
        })
        .collect()
}

/// The targets of the inline links of one line, code spans left out.
fn links(line: &str) -> Vec<String> {
    let text: String = line.split('`').step_by(2).collect::<Vec<_>>().join("code");
    text.split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .map(|(target, _)| target.to_owned())
        .collect()
}

fn broken_link(page: &Path, target: &str) -> Result<Option<String>> {
    if target.contains("://") || target.starts_with("mailto:") {
        return Ok(None);
    }
    let (file, fragment) = target.split_once('#').unwrap_or((target, ""));
    let path = if file.is_empty() {
        page.to_path_buf()
    } else {
        page.parent().ok_or("page without a directory")?.join(file)
    };
    if !path.exists() {
        return Ok(Some(format!("{}: no file {target}", page.display())));
    }
    if fragment.is_empty() || path.extension().is_none_or(|found| found != "md") {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    let found = prose(&text)
        .iter()
        .any(|line| line.starts_with('#') && anchor(line) == fragment);
    Ok((!found).then(|| format!("{}: no heading {target}", page.display())))
}

#[test]
fn relative_links_lead_to_a_file_and_a_heading() -> Result {
    let mut broken = Vec::new();
    let mut checked = 0_usize;
    for page in pages()? {
        let text = std::fs::read_to_string(&page)?;
        for target in prose(&text).into_iter().flat_map(links) {
            checked += 1;
            broken.extend(broken_link(&page, &target)?);
        }
    }
    assert!(checked > 0, "no links found");
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    Ok(())
}

#[test]
fn examples_are_admitted_with_plays() -> Result {
    // The defaults of the command line, so that an example works as written.
    let options = ruxel_config::EvalOptions::default();
    for path in examples()? {
        let config = ruxel_config::eval_config(&path, &options)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let plays = config["plays"].as_array().ok_or("no plays")?;
        assert!(!plays.is_empty(), "{}: no plays", path.display());
    }
    Ok(())
}

/// A reader copies the text of the page, so a page shows a whole example or
/// none of it.
#[test]
fn quoted_workflows_have_the_text_of_an_example() -> Result {
    let examples = examples()?
        .iter()
        .map(std::fs::read_to_string)
        .collect::<std::io::Result<Vec<_>>>()?;
    let page = std::fs::read_to_string(root().join("README.md"))?;
    let quoted: Vec<&str> = page
        .split("```pkl\n")
        .skip(1)
        .filter_map(|rest| rest.split_once("```").map(|(code, _)| code))
        .collect();
    assert!(!quoted.is_empty(), "README.md quotes no workflow");
    for code in quoted {
        assert!(
            examples.iter().any(|example| example == code),
            "README.md quotes a workflow that is no file in examples/:\n{code}"
        );
    }
    Ok(())
}
