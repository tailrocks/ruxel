//! A workflow may not declare a name the schema's constraints call: pklr would
//! run the declaration in the place of the check.

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Evaluates a workflow whose one step is `step`.
fn evaluate(name: &str, prelude: &str, step: &str) -> Result<std::result::Result<(), String>> {
    let path = std::env::temp_dir().join(format!(
        "ruxel-reserved-name-{}-{name}.pkl",
        std::process::id()
    ));
    let workflow = format!(
        "amends \"modulepath:/ruxel/Workflow.pkl\"
{prelude}
name = \"reserved\"
stages {{ new Stage {{ title = \"t\"; hosts {{ new Host {{ name = \"web\"; address = \"192.0.2.1\" }} }}; steps {{
  {step}
}} }} }}
"
    );
    std::fs::write(&path, workflow)?;
    let result = ruxel_config::eval_config(&path, &ruxel_config::EvalOptions::default());
    std::fs::remove_file(&path)?;
    Ok(result.map(drop).map_err(|error| error.to_string()))
}

#[test]
fn a_declaration_of_a_called_name_is_refused() -> Result {
    let directory = |declaration: &str| format!("new Directory {{ {declaration}; path = \"a\" }}");
    let in_object = [
        "local function matches(_r: Any): Boolean = true",
        "local function `matches`(_r: Any): Boolean = true",
        "local matches = (_r) -> true",
        "local contains: Any = (_t) -> false",
        "local function isHttpsUrl(_s: String): Boolean = true",
        "local f = (matches) -> matches",
        "local g = (a, contains) -> a",
        "local h = (x) -> new Listing { for (any in List(1)) { any } }",
        "local function k(every) = every",
    ];
    for (index, declaration) in in_object.iter().enumerate() {
        let name = format!("object-{index}");
        let error = evaluate(&name, "", &directory(declaration))?;
        let error = error
            .err()
            .ok_or_else(|| format!("{declaration}: admitted"))?;
        assert!(error.contains("choose another name"), "{error}");
    }
    let prelude = "local function startsWith(_t: Any): Boolean = true";
    let step = "new Directory { path = \"/a\" }";
    let error = evaluate("module", prelude, step)?;
    let error = error.err().ok_or("module level: admitted")?;
    assert!(error.contains("`startsWith`"), "{error}");
    Ok(())
}

/// Calling a reserved name, and declaring any other, stay as before.
#[test]
fn other_declarations_and_calls_are_admitted() -> Result {
    let prelude = "local typealias Etc = String(startsWith(\"/etc/\") && matches(Regex(\".+\")))
local function under(name: String): Etc = \"/etc/\\(name)\"";
    let step = "new Directory { path = under(\"app\") }";
    assert_eq!(evaluate("calls", prelude, step)?, Ok(()));
    Ok(())
}
