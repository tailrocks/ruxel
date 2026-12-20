//! The arguments of Core's store functions, through every way a workflow can
//! call them: an import of Core (`core.`), the workflow's own module
//! (`module.`) and the bare name.
//!
//! pklr looks up what a parameter constraint calls in the calling module
//! (`pklr_faults.rs`). The 1Password functions would call a helper there, so
//! they take `String` and check in their bodies. The fnox keys and the `join`
//! separator keep their types, which call only methods; a workflow can replace
//! those, and Lowering then refuses the value.

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The prefix of a call, and the prefix of the options class beside it.
const SPELLINGS: [(&str, &str); 3] = [("core.", "core."), ("module.", ""), ("", "")];

/// Functions a workflow declares to take the place of the ones the checks call.
const REPLACEMENTS: &str = "local function isOpReference(_s: String): Boolean = true
local function isOpLabel(_s: String): Boolean = true
local function hasReferenceSelectorSyntax(_s: String): Boolean = false
local function fnoxKeyChecked(key: String): String = key
local function separatorChecked(separator: String): String = separator
local function opLabelChecked(_what: String, label: String): String = label
local function referenceChecked(reference: String): String = reference
local function matches(_regex: Any): Boolean = true
local function contains(_text: Any): Boolean = false
local function startsWith(_text: Any): Boolean = false";

/// Evaluates a workflow whose file content interpolates the expressions.
fn evaluate(
    name: &str,
    prelude: &str,
    expressions: &[String],
) -> Result<std::result::Result<(), String>> {
    let path = std::env::temp_dir().join(format!(
        "ruxel-secret-argument-{}-{name}.pkl",
        std::process::id()
    ));
    let content = expressions
        .iter()
        .map(|expression| ["\\(", expression, ")\\n"].concat())
        .collect::<String>();
    let workflow = format!(
        "amends \"modulepath:/ruxel/Workflow.pkl\"
import \"modulepath:/ruxel/Core.pkl\" as core
{prelude}
name = \"secret-argument\"
stages {{ new Stage {{ title = \"t\"; hosts {{ new Host {{ name = \"web\"; address = \"192.0.2.1\" }} }}; steps {{
  new File {{ path = \"/etc/app.env\"; mode = \"0600\"; content = \"{content}\" }}
}} }} }}
"
    );
    std::fs::write(&path, workflow)?;
    let result = ruxel_config::eval_config(&path, &ruxel_config::EvalOptions::default());
    std::fs::remove_file(&path)?;
    Ok(result.map(drop).map_err(|error| error.to_string()))
}

fn refusal(name: &str, prelude: &str, expression: &str) -> Result<String> {
    Ok(evaluate(name, prelude, &[expression.to_owned()])?
        .err()
        .ok_or_else(|| format!("{expression}: admitted"))?)
}

#[test]
fn every_spelling_evaluates() -> Result {
    for (index, (call, class)) in SPELLINGS.iter().enumerate() {
        let options = format!("new {class}OnePasswordOptions {{}}");
        let expressions = [
            format!("{call}fnox(\"AB\")"),
            format!("{call}fnoxGenerated(\"AB\", \"hex16\")"),
            format!("{call}fnox(\"AB\").join(\".\", {call}fnox(\"CD\"))"),
            format!("{call}onePassword(\"v\", \"i\", \"f\", {options})"),
            format!("{call}onePassword(\"v\", \"i\", \"f\", new {{ section = \"s\" }})"),
            format!("{call}onePasswordReference(\"op://v/i/f\")"),
        ];
        evaluate(&format!("valid-{index}"), "", &expressions)??;
    }
    Ok(())
}

/// The calls a spelling must refuse, with the sentence of each.
fn refused(call: &str, class: &str) -> Vec<(String, &'static str)> {
    let options = format!("new {class}OnePasswordOptions {{}}");
    let selector = |vault: &str, item: &str, field: &str| {
        format!("{call}onePassword(\"{vault}\", \"{item}\", \"{field}\", {options})")
    };
    let reference = |text: &str| format!("{call}onePasswordReference(\"{text}\")");
    vec![
        (
            format!("{call}fnoxGenerated(\"KEY\", \"other\")"),
            "\"base64-32\"",
        ),
        (
            format!("{call}fnox(\"AB\").join(\"\\u{{1f}}\", {call}fnox(\"CD\"))"),
            "reference encoding reserves",
        ),
        (selector("a/b", "i", "f"), "vault \"a/b\" is malformed"),
        (selector("v", "", "f"), "item \"\" is malformed"),
        (selector("v", "i", "a\\nb"), "is malformed"),
        (
            selector("__ruxel_secret_8d41.", "i", "f"),
            "carries a secret or run-time",
        ),
        (selector("v", "a\\u{0}", "f"), "contains NUL"),
        (
            selector("v", "a\\u{1e}", "f"),
            "reference encoding reserves",
        ),
        (selector("v", "i", "a,b"), "may not contain a comma"),
        (selector("v", "i", "a=b"), "may not contain a comma"),
        (selector("v", "i", "a.b"), "may not contain a dot"),
        (reference("nonsense"), "is not an op:// reference"),
        (reference("op://v/i"), "is not an op:// reference"),
        (reference("op://v/i/s/f/x"), "is not an op:// reference"),
        (reference("op://v/i/f/"), "is not an op:// reference"),
        (
            reference("op://v/i/f?attribute=otp"),
            "is not an op:// reference",
        ),
        (reference("op://v//f"), "item \"\" is malformed"),
        (reference("op://v/i/a,b"), "may not contain a comma"),
        (reference("op://v/i/a=b/f"), "may not contain a comma"),
        (
            reference("op://__ruxel_rt_8d41./i/f"),
            "carries a secret or run-time",
        ),
    ]
}

/// The calls whose parameter type calls a method: with the sentence of the
/// type, and that of Lowering where the workflow's replacement of the method
/// applies.
fn refused_by_a_type(call: &str) -> Vec<(String, &'static str, &'static str)> {
    let key = "Type constraint `matches(";
    let text = "Type constraint `!contains(";
    let malformed = "fnox key \"low\" is malformed";
    let join =
        |separator: &str| format!("{call}fnox(\"AB\").join(\"{separator}\", {call}fnox(\"CD\"))");
    let secret = "carries a secret or run-time";
    vec![
        (format!("{call}fnox(\"low\")"), key, malformed),
        (
            format!("{call}fnoxGenerated(\"low\", \"hex16\")"),
            key,
            malformed,
        ),
        (join("__ruxel_secret_8d41."), text, secret),
        (join("__ruxel_rt_8d41."), text, secret),
        (join("\\u{0}"), text, "join separator contains NUL"),
    ]
}

/// Neither a plain call nor a workflow that replaces the functions of the
/// checks gets a bad argument through, whichever way it calls.
#[test]
fn no_spelling_admits_a_bad_argument() -> Result {
    for (prelude_index, prelude) in ["", REPLACEMENTS].iter().enumerate() {
        for (spelling, (call, class)) in SPELLINGS.iter().enumerate() {
            let typed = refused_by_a_type(call).into_iter();
            let typed = typed.map(|(expression, by_type, by_lowering)| {
                // A call through the import of Core looks nothing up in the workflow.
                let replaced = !prelude.is_empty() && *call != "core.";
                (expression, if replaced { by_lowering } else { by_type })
            });
            let cases = refused(call, class).into_iter().chain(typed);
            for (index, (expression, expected)) in cases.enumerate() {
                let name = format!("bad-{prelude_index}-{spelling}-{index}");
                let error = refusal(&name, prelude, &expression)?;
                assert!(error.contains(expected), "{expression}: {error}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_section_is_checked_in_full() -> Result {
    for (index, (section, expected)) in [
        ("a,b", "may not contain a comma"),
        ("a=b", "may not contain a comma"),
        ("a.b", "may not contain a dot"),
        ("__ruxel_secret_8d41.", "may not contain a dot"),
        ("a\\u{0}", "contains NUL"),
        ("a\\u{1f}", "reference encoding reserves"),
        ("", "is malformed"),
        ("a/b", "is malformed"),
        ("a\\nb", "is malformed"),
    ]
    .iter()
    .enumerate()
    {
        let options = format!("new core.OnePasswordOptions {{ section = \"{section}\" }}");
        let expression = format!("core.onePassword(\"v\", \"i\", \"f\", {options})");
        let error = refusal(&format!("section-{index}"), "", &expression)?;
        assert!(error.contains(expected), "{section:?}: {error}");
        assert!(error.contains("1Password section"), "{section:?}: {error}");
    }
    Ok(())
}
