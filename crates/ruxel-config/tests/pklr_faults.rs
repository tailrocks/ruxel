//! Where the pinned pklr checks as Pkl 0.33.1 does, and the one fault that is
//! left (`docs/design/pkl-authoring-and-pklr.md`). Each reduced case here was
//! run through the official `pkl eval -f json`, and a test asserts what it
//! printed. The dotted-listing test pins a fault: it fails when pklr fixes it,
//! and then the rule can go.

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

/// A `local` member, a `hidden` property and a `local` function all read the
/// value of an amendment, as in Pkl.
#[test]
fn a_local_member_reads_the_amended_value() -> Result {
    for verb in ["amends", "extends"] {
        let main = format!("{verb} \"base.pkl\"\nname = \"set\"\n");
        let module = value(
            &format!("local-{verb}"),
            &[("main.pkl", &main), ("base.pkl", READERS)],
        )?;
        assert_eq!(module["fromLocal"], "set", "{module}");
        assert_eq!(module["fromHidden"], "set", "{module}");
        assert_eq!(module["fromFunction"], "set", "{module}");
    }
    Ok(())
}

const TYPED: &str = "open module base
number: Int(this <= 10) = 0
numbers: Listing<Int(this <= 10)> = new {}
";

/// An amending module that overrides an inherited module property is checked
/// against its type and its constraint, as a `Listing` is.
#[test]
fn an_overridden_module_property_is_checked() -> Result {
    for (name, set, message) in [
        (
            "constraint",
            "number = 20",
            "Type constraint `this <= 10` violated.",
        ),
        (
            "type",
            "number = \"text\"",
            "Expected value of type `Int`, but got type `String`.",
        ),
        (
            "amended",
            "numbers { 20 }",
            "Type constraint `this <= 10` violated.",
        ),
        (
            "assigned",
            "numbers = new { 20 }",
            "Type constraint `this <= 10` violated.",
        ),
    ] {
        let main = format!("amends \"base.pkl\"\n{set}\n");
        let error = refusal(name, &[("main.pkl", &main), ("base.pkl", TYPED)])?;
        assert!(error.contains(message), "{name}: {error}");
    }
    Ok(())
}

/// `Workflow.name` is the served module property with a constraint that a
/// workflow overrides, and the override is checked against it.
#[test]
fn an_empty_workflow_name_is_refused_by_its_constraint() -> Result {
    let main = "amends \"modulepath:/ruxel/Workflow.pkl\"\nname = \"\"\nstages {}\n";
    let error = refusal("workflow-name", &[("main.pkl", main)])?;
    assert!(
        error.contains("Type constraint `length > 0` violated."),
        "{error}"
    );
    Ok(())
}

/// `new {}` as a function argument takes the parameter's type, and its
/// constraints are checked.
#[test]
fn a_new_object_as_an_argument_takes_the_parameter_type() -> Result {
    let length = "function length(items: Listing<String>): Int = items.length\n";
    let bare = format!("{length}x = length(new {{}})\n");
    assert_eq!(value("bare-listing", &[("main.pkl", &bare)])?["x"], 0);
    let named = format!("{length}x = length(new Listing {{}})\n");
    assert_eq!(value("named-listing", &[("main.pkl", &named)])?["x"], 0);
    let class = "class Options { section: String(!isEmpty)? = null }
function section(options: Options): String = options.section ?? \"none\"
";
    let empty = format!("{class}x = section(new {{ section = \"\" }})\n");
    let error = refusal("class-empty", &[("main.pkl", &empty)])?;
    assert!(
        error.contains("Type constraint `!isEmpty` violated."),
        "{error}"
    );
    let set = format!("{class}x = section(new {{ section = \"a\" }})\ny = section(new {{}})\n");
    let module = value("class-set", &[("main.pkl", &set)])?;
    assert_eq!((&module["x"], &module["y"]), (&"a".into(), &"none".into()));
    Ok(())
}

const HELPER: &str = "open module base
typealias Label = String(isLabel(this))
const local function isLabel(s: String): Boolean = s.startsWith(\"Z\")
function label(text: Label): String = text
";

/// The function a parameter constraint calls is looked up in the module that
/// declares it, however the call goes: through a module that extends or
/// amends the declaring one, through the bare name, or through an import. A
/// function of the same name in the caller does not take its place.
#[test]
fn a_constraint_helper_is_resolved_where_it_is_declared() -> Result {
    let call = |main: &str, name: &str| eval(name, &[("main.pkl", main), ("base.pkl", HELPER)]);
    for (name, caller) in [("module", "module.label"), ("bare", "label")] {
        let main = format!("extends \"base.pkl\"\nx = {caller}(\"Zed\")\ny = {caller}(\"a\")\n");
        let error = call(&main, &format!("helper-{name}-refused"))?
            .err()
            .ok_or("evaluated")?;
        assert!(
            error.contains("Type constraint `isLabel(this)` violated."),
            "{error}"
        );
        let main = format!("extends \"base.pkl\"\nx = {caller}(\"Zed\")\n");
        let result = serde_json::from_str::<serde_json::Value>(&call(&main, name)??)?;
        assert_eq!(result["x"], "Zed", "{name}: {result}");
    }
    let shadowed = "amends \"base.pkl\"
local function isLabel(_s: String): Boolean = true
local taken = label(\"a\")
output { value = taken }
";
    let error = refusal(
        "helper-shadowed",
        &[("main.pkl", shadowed), ("base.pkl", HELPER)],
    )?;
    assert!(
        error.contains("Type constraint `isLabel(this)` violated."),
        "{error}"
    );
    let imported = "import \"base.pkl\" as base\nx = base.label(\"Zed\")\n";
    let result = serde_json::from_str::<serde_json::Value>(&call(imported, "helper-imported")??)?;
    assert_eq!(result["x"], "Zed", "{result}");
    Ok(())
}

/// A constrained alias reached through a dotted import is checked on a
/// property, a parameter and a return type, as Pkl does. A constrained
/// `Listing` alias reached so still refuses its `= new {}` default, which
/// Pkl accepts as an empty listing: this part pins a fault of the fork (gap
/// 14), and the test fails when the fork fixes it.
#[test]
fn a_dotted_listing_alias_refuses_its_new_default() -> Result {
    let types = "typealias Low = String(matches(Regex(\"[a-z]+\")))
typealias Lows = Listing<String>(length < 9)
";
    let call = |name: &str, body: &str| {
        let main = format!("import \"types.pkl\" as types\n{body}\n");
        eval(name, &[("main.pkl", &main), ("types.pkl", types)])
    };
    let property = call("dotted-property", "x: types.Low = \"A\"")?;
    assert!(property.is_err(), "a property is checked");
    let listing = "class C { v: types.Lows = new {} }\nx = new C {}";
    let error = call("dotted-listing", listing)?
        .err()
        .ok_or("the fork fixed it")?;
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
        let error = call(name, body)?.err().ok_or("admitted")?;
        assert!(
            error.contains("Type constraint `matches(Regex(\"[a-z]+\"))` violated"),
            "{name}: {error}"
        );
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

/// On a property, no function written in the caller, the module or the
/// amended object takes the place of a constraint's helper or method. A
/// module-level function named like a method is refused by ruxel before the
/// constraint runs (`reserved_names.rs`), and Pkl refuses the value as well.
#[test]
fn a_property_constraint_cannot_be_replaced() -> Result {
    let helper = "local function isLabel(_s: String): Boolean = true";
    let method = "local function matches(_regex: Any): Boolean = true";
    let helper_violated = "Type constraint `isLabel(this)` violated.";
    let method_violated = "Type constraint `matches(Regex(\"[a-z]+\"))` violated.";
    for (name, prelude, body, message) in [
        (
            "plain-helper",
            "",
            "label = \"a\"".to_owned(),
            helper_violated,
        ),
        (
            "module-helper",
            helper,
            "label = \"a\"".to_owned(),
            helper_violated,
        ),
        (
            "object-helper",
            "",
            format!("{helper}; label = \"a\""),
            helper_violated,
        ),
        (
            "plain-method",
            "",
            "low = \"A\"".to_owned(),
            method_violated,
        ),
        (
            "module-method",
            method,
            "low = \"A\"".to_owned(),
            "choose another name",
        ),
    ] {
        let main =
            format!("import \"base.pkl\" as base\n{prelude}\nx = new base.Checked {{ {body} }}\n");
        let error = refusal(name, &[("main.pkl", &main), ("base.pkl", CHECKED)])?;
        assert!(error.contains(message), "{name}: {error}");
    }
    Ok(())
}

/// A `for` generator that writes an entry makes it readable by its bare name,
/// so a function written under a computed key could replace the method a
/// constraint calls. `src/eval/reserved.rs` cannot see a key built at run
/// time, but the constraint is checked where it is declared, so the entry
/// takes no place. Pkl refuses the value in all three cases. Each reduced
/// case reads `holder` from the object, since Pkl cannot render the function
/// entry itself.
#[test]
fn a_generated_entry_cannot_replace_a_constraint_method() -> Result {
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
            "import \"base.pkl\"\nx = new Dynamic {{\n  {generator}\n  holder = new base.Holder {{ pattern = \"zzz\" }}\n}}.holder\n"
        );
        let error = refusal(name, &[("main.pkl", &main), ("base.pkl", base)])?;
        assert!(
            error.contains("Type constraint `matches(Regex(\"a+\"))` violated."),
            "{name}: {error}"
        );
    }
    Ok(())
}
