//! Keeps the documentation true: each example evaluates, a workflow that a
//! page quotes has the text of an example, the reference lists every step and
//! field of the schema, and each relative inline link leads to a file and a
//! heading that exist.

use std::collections::{BTreeMap, BTreeSet};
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

/// The pages of the root directory, every page below `docs` and the READMEs of the
/// crates, examples and tests.
fn pages() -> Result<Vec<PathBuf>> {
    let mut files = ["README.md", "CHANGELOG.md", "CONTRIBUTING.md"]
        .map(|name| root().join(name))
        .to_vec();
    for directory in ["docs", "crates", "examples", "tests"] {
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
        // An inventory or a recipe is a library, and a workflow imports it.
        if !std::fs::read_to_string(&path)?.contains("amends \"modulepath:/ruxel/Workflow.pkl\"") {
            continue;
        }
        let config = ruxel_config::eval_config(&path, &options)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let plays = config["plays"].as_array().ok_or("no plays")?;
        assert!(!plays.is_empty(), "{}: no plays", path.display());
    }
    Ok(())
}

/// The Pkl code blocks of a page.
fn quoted(page: &str) -> Vec<&str> {
    page.split("```pkl\n")
        .skip(1)
        .filter_map(|rest| rest.split_once("```").map(|(code, _)| code))
        .collect()
}

/// A reader copies the text of the README, so it shows a whole example. The
/// other pages explain one part at a time, so they show lines of an example.
#[test]
fn quoted_workflows_have_the_text_of_an_example() -> Result {
    let examples = examples()?
        .iter()
        .map(std::fs::read_to_string)
        .collect::<std::io::Result<Vec<_>>>()?;
    let readme = std::fs::read_to_string(root().join("README.md"))?;
    let code = quoted(&readme);
    assert!(!code.is_empty(), "README.md quotes no workflow");
    for code in code {
        assert!(
            examples.iter().any(|example| example == code),
            "README.md quotes a workflow that is no file in examples/:\n{code}"
        );
    }
    for page in pages()? {
        for code in quoted(&std::fs::read_to_string(&page)?) {
            assert!(
                examples
                    .iter()
                    .any(|example| format!("\n{example}").contains(&format!("\n{code}"))),
                "{} quotes lines that are in no file in examples/:\n{code}",
                page.display()
            );
        }
    }
    Ok(())
}

const LAYERS: [&str; 6] = ["Core", "Linux", "Debian", "Systemd", "Storage", "Postgres"];

/// Classes that a workflow never writes with `new`: functions make them, or
/// Ruxel does.
const MADE_BY_FUNCTIONS: [&str; 6] = [
    "CurrentHost",
    "Recipe",
    "SecretText",
    "SecretAnswer",
    "SecretName",
    "SecretPassword",
];

/// A class of the workflow schema.
struct Class {
    is_step: bool,
    /// Each field with its default as the reference writes it.
    fields: BTreeMap<String, String>,
}

/// The default of a field, from the text after `name: `.
fn default_of(declaration: &str) -> String {
    match declaration.rsplit_once(" = ") {
        Some((_, "null")) => "none".to_owned(),
        Some((_, "new {}")) => "empty".to_owned(),
        Some((_, value)) => format!("`{value}`"),
        None => {
            let collection =
                declaration.starts_with("Listing<") || declaration.starts_with("Mapping<");
            if collection && !declaration.contains("(!isEmpty") {
                "empty".to_owned()
            } else {
                "required".to_owned()
            }
        }
    }
}

/// The classes of the workflow layers under the names that a workflow uses,
/// such as `File` and `linux.User`.
fn schema_classes() -> Result<BTreeMap<String, Class>> {
    let mut classes = BTreeMap::new();
    for layer in LAYERS {
        let text = std::fs::read_to_string(root().join(format!("schema/ruxel/{layer}.pkl")))?;
        let mut current = None;
        for line in text.lines() {
            let class = line
                .strip_prefix("abstract class ")
                .or_else(|| line.strip_prefix("class "));
            if let Some(rest) = class {
                let name = rest.split(' ').next().unwrap_or_default();
                current = None;
                if MADE_BY_FUNCTIONS.contains(&name) {
                    continue;
                }
                let name = if layer == "Core" {
                    name.to_owned()
                } else {
                    format!("{}.{name}", layer.to_lowercase())
                };
                let is_step = ["extends Step", "extends Action", "extends core.Step"]
                    .iter()
                    .any(|base| rest.contains(base))
                    && !line.starts_with("abstract");
                classes.insert(
                    name.clone(),
                    Class {
                        is_step,
                        fields: BTreeMap::new(),
                    },
                );
                current = Some(name);
            } else if line.starts_with('}') {
                current = None;
            } else if let Some(class) = current.as_ref().and_then(|name| classes.get_mut(name))
                && let Some(field) = line.strip_prefix("  ")
                && let Some((name, declaration)) = field.split_once(": ")
                && !name.is_empty()
                && name.chars().all(char::is_alphanumeric)
            {
                class
                    .fields
                    .insert(name.to_owned(), default_of(declaration));
            }
        }
    }
    Ok(classes)
}

/// The cells of a table row.
fn cells(line: &str) -> Vec<&str> {
    line.trim_matches('|').split(" | ").map(str::trim).collect()
}

#[test]
fn the_reference_has_every_field_of_the_schema() -> Result {
    let page = std::fs::read_to_string(root().join("docs/reference/steps.md"))?;
    let mut documented: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current = None;
    for line in page.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            let name = heading.trim_matches('`').to_owned();
            documented.insert(name.clone(), BTreeMap::new());
            current = Some(name);
        } else if line.starts_with("## ") {
            current = None;
        } else if line.starts_with("| `")
            && let Some(fields) = current.as_ref().and_then(|name| documented.get_mut(name))
            && let [field, default, ..] = cells(line).as_slice()
        {
            fields.insert(field.trim_matches('`').to_owned(), (*default).to_owned());
        }
    }
    let schema: BTreeMap<_, _> = schema_classes()?
        .into_iter()
        .map(|(name, class)| (name, class.fields))
        .collect();
    assert!(schema.len() > LAYERS.len(), "the schema was not read");
    assert_eq!(documented, schema, "docs/reference/steps.md differs");
    Ok(())
}

#[test]
fn the_support_table_has_every_step() -> Result {
    let page = std::fs::read_to_string(root().join("docs/reference/support.md"))?;
    let listed: BTreeSet<String> = page
        .lines()
        .filter(|line| line.starts_with("| [`"))
        .filter_map(|line| line.split('`').nth(1).map(str::to_owned))
        .collect();
    let steps: BTreeSet<String> = schema_classes()?
        .into_iter()
        .filter(|(_, class)| class.is_step)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(listed, steps, "docs/reference/support.md differs");
    Ok(())
}
