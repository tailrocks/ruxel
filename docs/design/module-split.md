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

The recipe class extends `Recipe` directly. The shape on `main` is the one in
`tests/workflow/recipes/`: the recipe module has
`extends "modulepath:/ruxel/Core.pkl"` and a class that `extends Recipe`. The
pinned pklr keeps the parent class of an imported class in the other shapes
too (`crates/ruxel-config/tests/pklr_module_path_parent.rs`,
`pklr_unnamed_parent.rs`), as official Pkl does. See
[Pkl authoring and pklr](pkl-authoring-and-pklr.md).

## Consequences

- A layer module repeats the Core typealiases it uses, because pklr drops the
  constraints of an alias reached through a dotted import on a parameter or
  return type.
  `crates/ruxel-config/tests/schema_layers.rs` pins each copy to the text in
  Core.
- Changing a name is a change to every caller. The language is pre-1.0, so a
  rename removes the old spelling and keeps no alias. The renames in
  `CHANGELOG.md` (`debian.Packages` to `debian.AptPackages`) follow this rule.
