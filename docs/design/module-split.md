# Module split

The workflow language is split by layer. A file imports only the layers it
uses and writes a qualified name, such as `debian.AptPackages`, so the imports
show which layers it touches. This page gives the reasons and the one rule that
looks like a style choice and is not. The table of modules is in
[workflow language](workflow-language.md#module-layers).

## The layers

`schema/ruxel/` holds `Core.pkl` (the shape and the steps tied to no system),
`Workflow.pkl`, `Linux.pkl`, `Systemd.pkl`, `Debian.pkl`, `Storage.pkl` and
`Postgres.pkl`. There is no single module that re-exports them.

## Why qualified names

The layer is information. `debian.AptPackages` cannot be mistaken for a future
block for another package manager, and an import list reads as a table of
contents for a file. The cost is a few characters on each step.

A re-exporting module would hide that information.

## Why a recipe extends Core one level deep

A recipe or inventory file extends `modulepath:/ruxel/Core.pkl`, so the
classes of Core (`Recipe`, `Step`, `Host`, `File`, `Command`) are unqualified.
Layer blocks come from imports with an alias. A workflow amends
`modulepath:/ruxel/Workflow.pkl`.

The recipe class extends `Recipe` directly. Do not write a recipe base class
that extends an imported class and then extend that base class in a second
module. The reason recorded in the authoring notes is that pklr loses the class
identity of a class reached through a second level of extension. `main`
does not hold a test that isolates this behavior, so treat it as a recorded
rule, not a pinned one. The nearest pinned defect is in
`crates/ruxel-config/tests/pklr_module_path_parent.rs`: pklr loses the parent
class of every class in a module when one property type names a class of another
module. See [Pkl authoring and pklr](pkl-authoring-and-pklr.md).

The shape on `main` that works is the one in `tests/workflow/recipes/`: the
recipe module has `extends "modulepath:/ruxel/Core.pkl"` and a class that
`extends Recipe`.

## Consequences

- A layer module repeats the Core typealiases it uses, because pklr drops the
  constraints of an alias reached through a dotted import on a parameter or
  return type.
  `crates/ruxel-config/tests/schema_layers.rs` pins each copy to the text in
  Core.
- Changing a name is a change to every caller. The language is pre-1.0, so a
  rename removes the old spelling and keeps no alias. The renames in
  `CHANGELOG.md` (`debian.Packages` to `debian.AptPackages`) follow this rule.
