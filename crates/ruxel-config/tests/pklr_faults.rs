//! Faults of the pinned pklr that the rules page records
//! (`docs/design/pkl-authoring-and-pklr.md`). Official Pkl 0.33.1 behaves
//! otherwise in each. A test that pins a fault fails when pklr fixes it; then
//! the rule can go.

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Evaluates the first file, with the others beside it.
fn eval(name: &str, files: &[(&str, &str)]) -> Result<std::result::Result<String, String>> {
    let directory =
        std::env::temp_dir().join(format!("ruxel-pklr-fault-{}-{name}", std::process::id()));
    drop(std::fs::remove_dir_all(&directory));
    std::fs::create_dir_all(&directory)?;
    for (file, text) in files {
        std::fs::write(directory.join(file), text)?;
    }
    let root = files.first().ok_or("no root module")?.0;
    let result = ruxel_config::eval(&directory.join(root), &ruxel_config::EvalOptions::default());
    std::fs::remove_dir_all(&directory)?;
    Ok(result
        .map(|value| value.to_string())
        .map_err(|error| error.to_string()))
}

fn value(name: &str, files: &[(&str, &str)]) -> Result<serde_json::Value> {
    Ok(serde_json::from_str(&eval(name, files)??)?)
}

fn refusal(name: &str, files: &[(&str, &str)]) -> Result<String> {
    Ok(eval(name, files)?
        .err()
        .ok_or_else(|| format!("{name}: evaluated"))?)
}

const READERS: &str = "open module base
name: String = \"default\"
local copied: String = name
hidden shown: String = name
local function current(): String = name
fromLocal = copied
fromHidden = shown
fromFunction = current()
";

/// A `local` member keeps the value from before a module amendment. A
/// `hidden` property and a `local` function see the amendment.
#[test]
fn a_local_member_reads_the_value_from_before_an_amendment() -> Result {
    for verb in ["amends", "extends"] {
        let main = format!("{verb} \"base.pkl\"\nname = \"set\"\n");
        let module = value(
            &format!("local-{verb}"),
            &[("main.pkl", &main), ("base.pkl", READERS)],
        )?;
        assert_eq!(module["fromLocal"], "default", "pklr fixed it: {module}");
        assert_eq!(module["fromHidden"], "set", "{module}");
        assert_eq!(module["fromFunction"], "set", "{module}");
    }
    Ok(())
}

const TYPED: &str = "open module base
number: Int(this <= 10) = 0
numbers: Listing<Int(this <= 10)> = new {}
";

/// An amending module that overrides an inherited module property is not
/// checked against its type or constraint. A `Listing` is still checked.
#[test]
fn an_overridden_module_property_is_not_checked() -> Result {
    for (name, set) in [("constraint", "20"), ("type", "\"text\"")] {
        let main = format!("amends \"base.pkl\"\nnumber = {set}\n");
        let module = eval(name, &[("main.pkl", &main), ("base.pkl", TYPED)])?;
        assert!(module.is_ok(), "pklr fixed it: {module:?}");
    }
    for (name, set) in [
        ("amended", "numbers { 20 }"),
        ("assigned", "numbers = new { 20 }"),
    ] {
        let main = format!("amends \"base.pkl\"\n{set}\n");
        let error = refusal(name, &[("main.pkl", &main), ("base.pkl", TYPED)])?;
        assert!(error.contains("this <= 10"), "{name}: {error}");
    }
    Ok(())
}

/// `Workflow.name` is the served module property with a constraint that a
/// workflow overrides, so the lowering checks it again.
#[test]
fn an_empty_workflow_name_is_refused_by_the_lowering() -> Result {
    let main = "amends \"modulepath:/ruxel/Workflow.pkl\"\nname = \"\"\nstages {}\n";
    let error = refusal("workflow-name", &[("main.pkl", main)])?;
    assert!(error.contains("The workflow needs a name"), "{error}");
    Ok(())
}

/// `new {}` as a function argument is a `Dynamic`, not the parameter's type.
#[test]
fn a_new_object_as_an_argument_is_dynamic() -> Result {
    let length = "function length(items: Listing<String>): Int = items.length\n";
    let bare = format!("{length}x = length(new {{}})\n");
    let error = refusal("bare-listing", &[("main.pkl", &bare)])?;
    assert!(error.contains("but got type `Dynamic`"), "{error}");
    let named = format!("{length}x = length(new Listing {{}})\n");
    assert_eq!(value("named-listing", &[("main.pkl", &named)])?["x"], 0);
    // A class parameter takes the `Dynamic`, whose properties no type checks.
    let class = "class Options { section: String(!isEmpty)? = null }
function section(options: Options): String = options.section ?? \"none\"
x = section(new { section = \"\" })
";
    let module = value("dynamic-class", &[("main.pkl", class)])?;
    assert_eq!(module["x"], "", "pklr fixed it: {module}");
    Ok(())
}

const HELPER: &str = "open module base
typealias Label = String(isLabel(this))
const local function isLabel(s: String): Boolean = s.startsWith(\"Z\")
function label(text: Label): String = text
";

/// The function a parameter constraint calls is looked up in the module that
/// extends or amends the declaring one, when the call goes through it.
#[test]
fn a_constraint_helper_is_resolved_in_the_calling_module() -> Result {
    let call = |main: &str, name: &str| eval(name, &[("main.pkl", main), ("base.pkl", HELPER)]);
    for (verb, caller) in [("extends", "module.label"), ("extends", "label")] {
        let main = format!("{verb} \"base.pkl\"\nx = {caller}(\"Zed\")\n");
        let error = call(&main, "helper-missing")?
            .err()
            .ok_or("pklr fixed it")?;
        assert!(error.contains("unknown method 'isLabel'"), "{error}");
    }
    let shadowed = "amends \"base.pkl\"
local function isLabel(_s: String): Boolean = true
local taken = label(\"a\")
output { value = taken }
";
    let module = value(
        "helper-shadowed",
        &[("main.pkl", shadowed), ("base.pkl", HELPER)],
    )?;
    assert_eq!(module, "a", "pklr fixed it: {module}");
    let imported = "import \"base.pkl\" as base\nx = base.label(\"Zed\")\n";
    call(imported, "helper-imported")??;
    Ok(())
}

/// A constrained alias reached through a dotted import is checked on a
/// property, and dropped on a parameter and a return type. A constrained
/// `Listing` alias reached so refuses its `= new {}` default.
#[test]
fn a_dotted_alias_is_dropped_on_parameters_and_returns() -> Result {
    let types = "typealias Low = String(matches(Regex(\"[a-z]+\")))
typealias Lows = Listing<String>(length < 9)
";
    let call = |name: &str, body: &str| {
        let main = format!("import \"types.pkl\" as types\n{body}\n");
        eval(name, &[("main.pkl", &main), ("types.pkl", types)])
    };
    let property = call("dotted-property", "x: types.Low = \"A\"")?;
    assert!(property.is_err(), "a property accepts anything again");
    let listing = "class C { v: types.Lows = new {} }\nx = new C {}";
    let error = call("dotted-listing", listing)?
        .err()
        .ok_or("pklr fixed it")?;
    assert!(error.contains("but got type `Dynamic`"), "{error}");
    for (name, body) in [
        (
            "dotted-parameter",
            "function f(s: types.Low): String = s\nx = f(\"A\")",
        ),
        (
            "dotted-return",
            "function f(s: String): types.Low = s\nx = f(\"A\")",
        ),
    ] {
        let result = call(name, body)?;
        assert!(result.is_ok(), "pklr fixed it: {result:?}");
    }
    Ok(())
}

const CHECKED: &str = "module base
typealias Label = String(isLabel(this))
typealias Low = String(matches(Regex(\"[a-z]+\")))
const local function isLabel(s: String): Boolean = s.startsWith(\"Z\")
class Checked {
  label: Label = \"Z\"
  low: Low = \"a\"
}
";

/// On a property, a function written inside the amended object takes the place
/// of a constraint's helper. ruxel refuses a module-level function that would
/// take the place of a method (`reserved_names.rs`).
#[test]
fn a_property_constraint_can_be_replaced() -> Result {
    let helper = "local function isLabel(_s: String): Boolean = true";
    let method = "local function matches(_regex: Any): Boolean = true";
    for (name, prelude, body, admitted) in [
        ("plain-helper", "", "label = \"a\"".to_owned(), false),
        ("module-helper", helper, "label = \"a\"".to_owned(), false),
        (
            "object-helper",
            "",
            format!("{helper}; label = \"a\""),
            true,
        ),
        ("plain-method", "", "low = \"A\"".to_owned(), false),
        ("module-method", method, "low = \"A\"".to_owned(), false),
    ] {
        let main =
            format!("import \"base.pkl\" as base\n{prelude}\nx = new base.Checked {{ {body} }}\n");
        let result = eval(name, &[("main.pkl", &main), ("base.pkl", CHECKED)])?;
        assert_eq!(result.is_ok(), admitted, "{name}: {result:?}");
    }
    Ok(())
}

/// A `for` generator that writes an entry makes it readable by its bare name,
/// so a function written under a computed key replaces the method a
/// constraint calls. `src/eval/reserved.rs` cannot see a key built at run
/// time; the old pklr did not expose such entries. When pklr fixes this, the
/// first two cases are refused and the rule can go.
#[test]
fn a_generated_entry_can_replace_a_constraint_method() -> Result {
    let base = "module base
typealias Pattern = String(matches(Regex(\"a+\")))
class Holder {
  pattern: Pattern = \"a\"
}
";
    for (name, generator) in [
        (
            "literal",
            "for (_ in List(1)) { [\"matches\"] = (_y) -> true }",
        ),
        (
            "computed",
            "for (key in List(\"matches\")) { [key] = (_y) -> true }",
        ),
        ("none", ""),
    ] {
        let main = format!(
            "import \"base.pkl\"\nx = new Dynamic {{\n  {generator}\n  holder = new base.Holder {{ pattern = \"zzz\" }}\n}}\n"
        );
        let result = eval(name, &[("main.pkl", &main), ("base.pkl", base)])?;
        assert_eq!(result.is_ok(), name != "none", "{name}: {result:?}");
    }
    Ok(())
}
