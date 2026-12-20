//! The pklr defect behind `stepParent` in the layer modules: of an imported
//! module, pklr loads only the members that a type of the importing module
//! names, and a parent class does not count. A module with
//! `class Holder extends core.Base` that names another member of `core` and
//! never names `core.Base` in a type gets a `Holder` without its parent.
//! Official Pkl keeps it.
//!
//! A user's recipe hits it when it imports Core and writes
//! `extends core.Recipe`. The documented form,
//! `extends "modulepath:/ruxel/Core.pkl"`, does not.
//!
//! The defect tests fail when pklr fixes it; then every `stepParent` and the
//! row in `docs/design/pkl-authoring-and-pklr.md` can go.

use std::path::{Path, PathBuf};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const CORE: &str = "module core

open class Base {
  hidden fixed kind = \"base\"
}

class Other {}
";

const HOLDER: &str = "module lib

import \"core.pkl\" as core

class Holder extends core.Base {
  other: core.Other? = null
}
";

const NAMING_THE_PARENT: &str = "
function parent(holder: core.Base): core.Base = holder
";

const REPRO: &str = "import \"core.pkl\" as core
import \"lib.pkl\" as lib

isBase = new lib.Holder {} is core.Base
";

const RECIPE: &str = "import \"modulepath:/ruxel/Core.pkl\" as core

class Motd extends core.Recipe {
  function steps(): Listing<core.Step> =
    new Listing { new core.Directory { path = \"/srv/motd\" } }
}
";

const RECIPE_NAMING_THE_PARENT: &str = "
function parent(recipe: core.Recipe): core.Recipe = recipe
";

const RECIPE_EXTENDING_CORE: &str = "extends \"modulepath:/ruxel/Core.pkl\"

class Motd extends Recipe {
  function steps(): Listing<Step> = new Listing { new Directory { path = \"/srv/motd\" } }
}
";

const WORKFLOW: &str = "amends \"modulepath:/ruxel/Workflow.pkl\"
import \"recipe.pkl\" as recipe

name = \"recipe-parent\"
stages { new Stage { title = \"t\"; hosts { new Host { name = \"web\"; address = \"192.0.2.1\" } }; steps { new recipe.Motd {} } } }
";

fn scratch(name: &str, files: &[(&str, &str)]) -> Result<PathBuf> {
    let directory = std::env::temp_dir().join(format!(
        "ruxel-pklr-unnamed-parent-{}-{name}",
        std::process::id()
    ));
    drop(std::fs::remove_dir_all(&directory));
    std::fs::create_dir_all(&directory)?;
    for (file, text) in files {
        std::fs::write(directory.join(file), text)?;
    }
    Ok(directory)
}

fn is_base(directory: &Path) -> Result<bool> {
    let value = ruxel_config::eval(
        &directory.join("main.pkl"),
        &ruxel_config::EvalOptions::default(),
    )?;
    Ok(value["isBase"]
        .as_bool()
        .ok_or("the repro answers isBase")?)
}

fn lower(name: &str, recipe: &str) -> Result<std::result::Result<(), String>> {
    let directory = scratch(name, &[("recipe.pkl", recipe), ("main.pkl", WORKFLOW)])?;
    let result = ruxel_config::eval_config(
        &directory.join("main.pkl"),
        &ruxel_config::EvalOptions::default(),
    );
    std::fs::remove_dir_all(&directory)?;
    Ok(result.map(drop).map_err(|error| error.to_string()))
}

#[test]
fn a_parent_that_no_type_names_is_dropped() -> Result {
    let files = [("core.pkl", CORE), ("lib.pkl", HOLDER), ("main.pkl", REPRO)];
    let directory = scratch("defect", &files)?;
    assert!(!is_base(&directory)?, "the defect is gone: pklr fixed it");
    std::fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn a_type_that_names_the_parent_keeps_it() -> Result {
    let holder = format!("{HOLDER}{NAMING_THE_PARENT}");
    let files = [
        ("core.pkl", CORE),
        ("lib.pkl", &holder),
        ("main.pkl", REPRO),
    ];
    let directory = scratch("workaround", &files)?;
    assert!(is_base(&directory)?, "the parent class is gone");
    std::fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn a_recipe_that_imports_core_loses_its_parent() -> Result {
    let error = lower("recipe-import", RECIPE)?
        .err()
        .ok_or("the defect is gone: pklr fixed it")?;
    assert!(
        error.contains("Expected value of type `Core#Step`"),
        "{error}"
    );
    Ok(())
}

#[test]
fn a_recipe_that_names_or_inherits_the_parent_lowers() -> Result {
    let named = format!("{RECIPE}{RECIPE_NAMING_THE_PARENT}");
    lower("recipe-named", &named)??;
    lower("recipe-extends", RECIPE_EXTENDING_CORE)??;
    Ok(())
}
