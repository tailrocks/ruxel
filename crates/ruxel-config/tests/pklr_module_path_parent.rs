//! A module the module path serves keeps the parent class of its own classes
//! when one of its property types names a class of another module.
//!
//! pklr used to lose it. The repro is two files and a root module:
//!
//! - `core.pkl` (in the module path) holds an `open class Base` and a
//!   `class SecretText`.
//! - `lib.pkl` (in the module path) imports `core.pkl` and holds
//!   `class Holder extends core.Base` with the property
//!   `value: String|core.SecretText`.
//! - the root module imports both and asks `step is core.Base`.
//!
//! Official Pkl 0.33.1 evaluates the three files and answers `true`, and
//! so does pklr now.
//!
//! `Debian.pkl` and `Postgres.pkl` still spell their secret answer unions with
//! a class of their own module (`SecretAnswer`), and the secret reaches it
//! through a function whose parameter names the secret class. The second test
//! pins that spelling.

use std::path::{Path, PathBuf};

const CORE: &str = "module core

open class Base {
  hidden fixed kind = \"base\"
}

class SecretText {
  hidden parts: String
}
";

const LIB_WITH_THE_FOREIGN_CLASS: &str = "module lib

import \"modulepath:/core.pkl\" as core

class Holder extends core.Base {
  hidden fixed kind = \"holder\"
  value: String|core.SecretText = \"x\"
}
";

const LIB_WITH_A_LOCAL_CLASS: &str = "module lib

import \"modulepath:/core.pkl\" as core

class SecretAnswer {
  reference: String
}

class Holder extends core.Base {
  hidden fixed kind = \"holder\"
  value: String|SecretAnswer = \"x\"
}
";

const MAIN: &str = "module main

import \"modulepath:/core.pkl\" as core
import \"modulepath:/lib.pkl\" as lib

step = new lib.Holder {}
isBase: Boolean = step is core.Base
";

/// The files of the repro, written into a directory of their own.
fn repro(directory: &Path, lib: &str) -> Result<(), String> {
    std::fs::create_dir_all(directory.join("mp")).map_err(|error| error.to_string())?;
    std::fs::write(directory.join("mp/core.pkl"), CORE).map_err(|error| error.to_string())?;
    std::fs::write(directory.join("mp/lib.pkl"), lib).map_err(|error| error.to_string())?;
    std::fs::write(directory.join("main.pkl"), MAIN).map_err(|error| error.to_string())?;
    Ok(())
}

fn is_base(directory: &Path) -> Result<bool, String> {
    let options = ruxel_config::EvalOptions {
        module_path: vec![directory.join("mp")],
        ..ruxel_config::EvalOptions::default()
    };
    let value = ruxel_config::eval(&directory.join("main.pkl"), &options)
        .map_err(|error| error.to_string())?;
    value["isBase"]
        .as_bool()
        .ok_or("the repro answers isBase".to_owned())
}

fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("ruxel-pklr-parent-{}-{name}", std::process::id()));
    drop(std::fs::remove_dir_all(&directory));
    directory
}

#[test]
fn a_property_type_that_names_a_class_of_another_module_keeps_the_parents() -> Result<(), String> {
    let directory = scratch("foreign");
    repro(&directory, LIB_WITH_THE_FOREIGN_CLASS)?;
    assert!(is_base(&directory)?, "the parent class is gone");
    drop(std::fs::remove_dir_all(&directory));
    Ok(())
}

#[test]
fn a_union_of_local_classes_keeps_the_parents() -> Result<(), String> {
    let directory = scratch("local");
    repro(&directory, LIB_WITH_A_LOCAL_CLASS)?;
    assert!(is_base(&directory)?, "the parent class is gone");
    drop(std::fs::remove_dir_all(&directory));
    Ok(())
}
