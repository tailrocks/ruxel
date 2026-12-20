//! The names the constraints of the served modules call. pklr looks each one
//! up where the checked object is written, so a declaration of the same name
//! there would take the place of the check.

use pklr::lexer::{StringPart, Token, TokenKind};
use pklr::{Error, Result};

const RESERVED: &[&str] = &[
    "IntSeq",
    "List",
    "Regex",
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

/// Refuse a module that declares a reserved name: `function name`, or `name`
/// followed by `=` or `:` (a property or parameter, which can hold a lambda).
/// A backtick name is the same identifier.
pub(super) fn check(tokens: &[Token], module: &str) -> Result<()> {
    let tokens: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != TokenKind::DocComment)
        .collect();
    let mut previous = None;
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
                let declared = previous == Some(&TokenKind::KwFunction)
                    || tokens.get(index + 1).is_some_and(|next| {
                        matches!(next.kind, TokenKind::Equals | TokenKind::Colon)
                    });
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
    use std::{collections::BTreeSet, path::Path};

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

    fn scan(directory: &Path, found: &mut BTreeSet<String>) -> Outcome {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                scan(&path, found)?;
                continue;
            }
            let tokens = pklr::lexer::lex_named(&std::fs::read_to_string(&path)?, "schema")?;
            let tokens: Vec<Token> = tokens
                .into_iter()
                .filter(|token| token.kind != TokenKind::DocComment)
                .collect();
            for index in 0..tokens.len() {
                let alias = index > 2 && tokens[index - 3].kind == TokenKind::KwTypeAlias;
                if tokens[index].kind == TokenKind::Colon
                    || alias && tokens[index - 1].kind == TokenKind::Equals
                {
                    let skip = usize::from(tokens[index].kind == TokenKind::Colon);
                    type_calls(&tokens[index + skip..], found);
                }
            }
        }
        Ok(())
    }

    /// A constraint that calls a new name must add it to the list.
    #[test]
    fn every_name_a_schema_constraint_calls_is_reserved() -> Outcome {
        let mut found = BTreeSet::new();
        scan(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/ruxel"),
            &mut found,
        )?;
        for known in ["matches", "toList", "isHttpsUrl", "isBetween"] {
            assert!(found.contains(known), "the scan missed {known}: {found:?}");
        }
        let missing: Vec<&String> = found
            .iter()
            .filter(|name| !RESERVED.contains(&name.as_str()))
            .collect();
        assert!(missing.is_empty(), "not reserved: {missing:?}");
        Ok(())
    }
}
