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
        "local m = new Mixin { matches -> this }",
        "local n = new Mixin { a, contains -> this }",
        "local o = new Mixin { matches, a -> this }",
        "local p = new Mixin { a, any, b -> this }",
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

/// Evaluates the first file, with the others beside it.
fn evaluate_files(name: &str, files: &[(&str, &str)]) -> Result<std::result::Result<(), String>> {
    let directory = std::env::temp_dir().join(format!(
        "ruxel-reserved-files-{}-{name}",
        std::process::id()
    ));
    drop(std::fs::remove_dir_all(&directory));
    std::fs::create_dir_all(&directory)?;
    for (file, text) in files {
        std::fs::write(directory.join(file), text)?;
    }
    let root = files.first().ok_or("no root module")?.0;
    let result = ruxel_config::eval(&directory.join(root), &ruxel_config::EvalOptions::default());
    std::fs::remove_dir_all(&directory)?;
    Ok(result.map(drop).map_err(|error| error.to_string()))
}

/// `List` and `Regex` are built-in constructors that no declaration replaces,
/// so they are not reserved and ordinary type spellings of them stay valid.
#[test]
fn a_constructor_cannot_be_replaced() -> Result {
    let base = "module base
typealias Pattern = String(matches(Regex(\"a+\")))
typealias Listed = String(List(\"a\").contains(this))
class Holder {
  pattern: Pattern = \"a\"
  listed: Listed = \"a\"
}
";
    let replacements = [
        (
            "object-regex",
            "",
            "local function Regex(_s: String): String = \".*\"; pattern = \"zzz\"",
        ),
        (
            "module-regex",
            "local function Regex(_s: String): String = \".*\"",
            "pattern = \"zzz\"",
        ),
        (
            "object-list",
            "",
            "local function List(_a: String): Listing<String> = new Listing { \"zzz\" }; listed = \"zzz\"",
        ),
        (
            "module-list",
            "local function List(_a: String): Listing<String> = new Listing { \"zzz\" }",
            "listed = \"zzz\"",
        ),
    ];
    for (name, top, body) in replacements {
        let main = format!("import \"base.pkl\"\n{top}\nx = new base.Holder {{ {body} }}\n");
        let error = evaluate_files(name, &[("main.pkl", &main), ("base.pkl", base)])?;
        let error = error
            .err()
            .ok_or_else(|| format!("{name}: replaced a check"))?;
        assert!(error.contains("Type constraint"), "{name}: {error}");
    }
    // A name that binds a module is no function, so the call fails closed.
    let alias_free = "import \"matches.pkl\"\nx = new base.Holder { pattern = \"zzz\" }";
    let main = format!("import \"base.pkl\"\n{alias_free}\n");
    let files = [
        ("main.pkl", main.as_str()),
        ("base.pkl", base),
        ("matches.pkl", "y = 1"),
    ];
    let error = evaluate_files("import-stem", &files)?;
    let error = error.err().ok_or("an import replaced a check")?;
    assert!(error.contains("Type constraint"), "{error}");
    let types = "local f = (a) -> a as List<String>
local pattern: Regex = Regex(\"a\")
local items: List = List()";
    let step = "new Directory { path = \"/a\" }";
    assert_eq!(evaluate("types", types, step)?, Ok(()));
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
