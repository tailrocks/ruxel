//! The names the constraints of the served modules call. pklr looks each one
//! up where the checked object is written, so a declaration of the same name
//! there would take the place of the check.

use pklr::lexer::{StringPart, Token, TokenKind};
use pklr::{Error, Result};

/// Built-in constructors that a constraint calls and that no declaration in
/// the checked object replaces: pklr resolves `List(…)` and `Regex(…)` before
/// it looks at the scope (`reserved_names.rs` pins that). They are ordinary
/// type names too, so they are not reserved.
#[cfg(test)]
const CONSTRUCTORS: &[&str] = &["List", "Regex"];

const RESERVED: &[&str] = &[
    "IntSeq",
    "any",
    "contains",
    "endsWith",
    "every",
    "filter",
    "flatMap",
    "hasWhitespace",
    "indexOf",
    "ipv6Groups",
    "isAscii",
    "isAuthority",
    "isBetween",
    "isDestination",
    "isDialablePort",
    "isHttpsUrl",
    "isIpv4",
    "isIpv6",
    "isIpv6Address",
    "isPort",
    "isScpGitUrl",
    "isSshGitUrl",
    "isSshSchemeUrl",
    "isUnspecified",
    "isZero",
    "lastIndexOf",
    "map",
    "matches",
    "split",
    "sshAuthorityHost",
    "sshAuthorityPort",
    "startsWith",
    "substring",
    "toInt",
    "toList",
    "toLowerCase",
    "tokens",
];

/// Refuse a module that declares a reserved name: after `function`, `name`
/// followed by `=` or `:` (a property or a typed parameter, which can hold a
/// lambda), `name` alone between `(`, `{` or `,` and `)`, `,` or `in` (an
/// untyped parameter, or a `for` variable), before `->` (the parameter of an object
/// body), or after `as` or `class`. A backtick name is the same identifier.
pub(super) fn check(tokens: &[Token], module: &str) -> Result<()> {
    let tokens: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != TokenKind::DocComment)
        .collect();
    let mut previous: Option<&TokenKind> = None;
    for (index, token) in tokens.iter().enumerate() {
        match &token.kind {
            TokenKind::InterpolatedString(parts) => {
                for part in parts {
                    if let StringPart::Tokens(nested) = part {
                        check(nested, module)?;
                    }
                }
            }
            TokenKind::Ident(name) if RESERVED.contains(&name.as_str()) => {
                let next = tokens.get(index + 1).map(|next| &next.kind);
                let bound = matches!(
                    previous,
                    Some(TokenKind::LParen | TokenKind::LBrace | TokenKind::Comma)
                ) && matches!(
                    next,
                    Some(TokenKind::RParen | TokenKind::Comma | TokenKind::KwIn)
                );
                let named = matches!(
                    previous,
                    Some(TokenKind::KwFunction | TokenKind::KwAs | TokenKind::KwClass)
                );
                let before_arrow = matches!(
                    next,
                    Some(TokenKind::Equals | TokenKind::Colon | TokenKind::Arrow)
                );
                let declared = named || before_arrow || bound;
                if declared {
                    return Err(Error::Eval(format!(
                        "{module}:{}: `{name}` is a name the schema's constraints call, so a \
                         declaration of it would replace a check; choose another name",
                        token.line
                    )));
                }
            }
            _ => {}
        }
        previous = Some(&token.kind);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::{BTreeMap, BTreeSet},
        path::Path,
    };

    type Outcome = std::result::Result<(), Box<dyn std::error::Error>>;

    /// The names a type's constraint calls without a receiver.
    fn bare_calls(group: &[Token], found: &mut BTreeSet<String>) {
        for (index, pair) in group.windows(2).enumerate() {
            let receiver = index > 0 && group[index - 1].kind == TokenKind::Dot;
            if let (TokenKind::Ident(name), TokenKind::LParen) = (&pair[0].kind, &pair[1].kind)
                && !receiver
            {
                found.insert(name.clone());
            }
        }
    }

    /// The calls of the constraints in the type that starts the tokens.
    fn type_calls(tokens: &[Token], found: &mut BTreeSet<String>) {
        let (mut parentheses, mut generics, mut start) = (0_usize, 0_usize, 0);
        for (index, token) in tokens.iter().enumerate() {
            match token.kind {
                TokenKind::LParen => {
                    if parentheses == 0 {
                        start = index + 1;
                    }
                    parentheses += 1;
                }
                TokenKind::RParen if parentheses > 0 => {
                    parentheses -= 1;
                    if parentheses == 0 {
                        bare_calls(&tokens[start..index], found);
                    }
                }
                _ if parentheses > 0 => {}
                TokenKind::Lt => generics += 1,
                TokenKind::Gt if generics > 0 => generics -= 1,
                TokenKind::Comma if generics > 0 => {}
                TokenKind::Ident(_)
                | TokenKind::StringLit(_)
                | TokenKind::Dot
                | TokenKind::Pipe
                | TokenKind::QuestionMark => {}
                _ => return,
            }
        }
    }

    /// The tokens with the ones inside string interpolations in place.
    fn flatten(tokens: &[Token]) -> Vec<Token> {
        let mut flat = Vec::new();
        for token in tokens {
            if let TokenKind::InterpolatedString(parts) = &token.kind {
                for part in parts {
                    if let StringPart::Tokens(nested) = part {
                        flat.extend(flatten(nested));
                    }
                }
            } else if token.kind != TokenKind::DocComment {
                flat.push(token.clone());
            }
        }
        flat
    }

    /// What each module-level function calls without a receiver.
    fn helper_calls(tokens: &[Token]) -> BTreeMap<String, BTreeSet<String>> {
        let mut bodies = BTreeMap::new();
        let mut open: Option<(String, usize)> = None;
        let mut depth = 0_usize;
        for (index, token) in tokens.iter().enumerate() {
            match token.kind {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            let starts_declaration = matches!(
                token.kind,
                TokenKind::KwConst
                    | TokenKind::KwLocal
                    | TokenKind::KwHidden
                    | TokenKind::KwFixed
                    | TokenKind::KwTypeAlias
                    | TokenKind::KwClass
                    | TokenKind::KwFunction
                    | TokenKind::KwOpen
                    | TokenKind::KwAbstract
                    | TokenKind::At
            );
            if depth == 0 && starts_declaration {
                if let Some((name, start)) = open.take() {
                    let mut calls = BTreeSet::new();
                    bare_calls(&tokens[start..index], &mut calls);
                    bodies.insert(name, calls);
                }
                if let (
                    TokenKind::KwFunction,
                    Some(Token {
                        kind: TokenKind::Ident(name),
                        ..
                    }),
                ) = (&token.kind, tokens.get(index + 1))
                {
                    open = Some((name.clone(), index + 2));
                }
            }
        }
        if let Some((name, start)) = open {
            let mut calls = BTreeSet::new();
            bare_calls(&tokens[start..], &mut calls);
            bodies.insert(name, calls);
        }
        bodies
    }

    fn schema_files(directory: &Path, files: &mut Vec<Vec<Token>>) -> Outcome {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                schema_files(&path, files)?;
            } else {
                let tokens = pklr::lexer::lex_named(&std::fs::read_to_string(&path)?, "schema")?;
                files.push(flatten(&tokens));
            }
        }
        Ok(())
    }

    /// Every name a constraint calls, directly or through the module-level
    /// functions it calls.
    fn scan(tokens: &[Token], found: &mut BTreeSet<String>) {
        let mut calls = BTreeSet::new();
        for index in 0..tokens.len() {
            let alias = index > 2 && tokens[index - 3].kind == TokenKind::KwTypeAlias;
            if tokens[index].kind == TokenKind::Colon
                || alias && tokens[index - 1].kind == TokenKind::Equals
            {
                let skip = usize::from(tokens[index].kind == TokenKind::Colon);
                type_calls(&tokens[index + skip..], &mut calls);
            }
        }
        let bodies = helper_calls(tokens);
        let mut pending: Vec<String> = calls.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            for called in bodies.get(&name).into_iter().flatten() {
                if calls.insert(called.clone()) {
                    pending.push(called.clone());
                }
            }
        }
        found.extend(calls);
    }

    /// A constraint that calls a new name must add it to the list.
    #[test]
    fn every_name_a_schema_constraint_calls_is_reserved() -> Outcome {
        let mut files = Vec::new();
        schema_files(&schema_directory(), &mut files)?;
        let mut found = BTreeSet::new();
        for tokens in &files {
            scan(tokens, &mut found);
        }
        for known in [
            "matches",
            "toList",
            "isHttpsUrl",
            "isBetween",
            "isIpv4",
            "isPort",
        ] {
            assert!(found.contains(known), "the scan missed {known}: {found:?}");
        }
        let missing: Vec<&String> = found
            .iter()
            .filter(|name| {
                !RESERVED.contains(&name.as_str()) && !CONSTRUCTORS.contains(&name.as_str())
            })
            .collect();
        assert!(missing.is_empty(), "not reserved: {missing:?}");
        Ok(())
    }

    fn schema_directory() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/ruxel")
    }

    /// An exact copy of a served module is exempt from the name check, which
    /// is sound only while it behaves like the original wherever it sits: the
    /// served modules reach each other by `modulepath:` and read nothing.
    #[test]
    fn served_modules_import_only_by_module_path_and_read_nothing() -> Outcome {
        let mut files = Vec::new();
        schema_files(&schema_directory(), &mut files)?;
        if files.is_empty() {
            return Err("no schema modules found".into());
        }
        for tokens in &files {
            for uri in pklr::parser::collect_imports(tokens) {
                assert!(
                    uri.starts_with("modulepath:/ruxel/") || uri.starts_with("pkl:"),
                    "{uri}"
                );
            }
            assert!(!tokens.iter().any(|token| matches!(
                token.kind,
                TokenKind::KwRead
                    | TokenKind::KwReadOrNull
                    | TokenKind::KwReadGlob
                    | TokenKind::KwImportStar
            )));
        }
        Ok(())
    }
}
