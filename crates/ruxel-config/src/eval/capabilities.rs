//! The host IO Ruxel gives pklr: the compiled-in modules from memory, files
//! through [`Confined`], and nothing else.

use super::confined::{Confined, normalize, not_found, refused};
use super::reserved;
use pklr::lexer::{StringPart, Token, TokenKind};
use pklr::{Error, EvalCapabilities, Result};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

/// The modules compiled into the binary, served from memory beneath a module
/// path directory that exists in no file system.
#[derive(Debug, Clone)]
pub(crate) struct Served {
    root: PathBuf,
    modules: Arc<BTreeMap<PathBuf, &'static str>>,
}

impl Served {
    /// Serve `modules`, named by their module path (`/ruxel/Core.pkl`),
    /// beneath the virtual directory `root`. The caller makes `root`
    /// unpredictable, so no `file:` URI can spell a served module.
    pub(crate) fn new(root: PathBuf, modules: &'static [(&'static str, String)]) -> Self {
        let modules = modules
            .iter()
            .map(|(path, source)| {
                let path = Path::new(path.trim_start_matches('/'));
                (path.to_path_buf(), source.as_str())
            })
            .collect();
        Self {
            root,
            modules: Arc::new(modules),
        }
    }

    /// The module path directory the modules are served beneath.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// `path` relative to the virtual directory, `None` for any other path.
    fn relative(&self, path: &Path) -> Option<PathBuf> {
        normalize(path)
            .strip_prefix(&self.root)
            .ok()
            .map(Path::to_path_buf)
    }

    fn get(&self, relative: &Path) -> Option<&'static str> {
        self.modules.get(relative).copied()
    }

    /// Whether `source` is, byte for byte, a served module or the exported
    /// form of one, which differs in the fingerprint it carries.
    fn is_copy(&self, source: &str) -> bool {
        self.modules.values().any(|module| *module == source)
            || crate::schema::exported_modules()
                .iter()
                .any(|(_, module)| module == source)
    }

    fn contains(&self, relative: &Path) -> bool {
        self.modules.keys().any(|path| path.starts_with(relative))
    }
}

/// The first refusal of an evaluation. Pkl code can catch an error (in
/// `pkl:test`, say) and go on with a fallback; the evaluation still fails.
#[derive(Debug, Clone, Default)]
pub(crate) struct Denial(Arc<OnceLock<String>>);

impl Denial {
    /// Remember `result`'s error if it is a refusal.
    fn note<T>(&self, result: Result<T>) -> Result<T> {
        if let Err(Error::Eval(message)) = &result {
            self.0.get_or_init(|| message.clone());
        }
        result
    }

    /// Fail if anything was refused.
    pub(crate) fn check(&self) -> Result<()> {
        match self.0.get() {
            Some(message) => Err(Error::Eval(message.clone())),
            None => Ok(()),
        }
    }
}

/// Host IO for configuration evaluation: the served modules, confined file
/// reads, no environment, no network, no writes. Every module read from a
/// file is checked before the evaluator sees it (see [`validate`]).
#[derive(Debug)]
pub(crate) struct Resources {
    files: Arc<Confined>,
    served: Served,
    denial: Denial,
    /// Each module is read once per evaluation.
    sources: BTreeMap<PathBuf, String>,
}

impl Resources {
    pub(crate) fn new(files: Arc<Confined>, served: Served, denial: Denial) -> Self {
        Self {
            files,
            served,
            denial,
            sources: BTreeMap::new(),
        }
    }

    /// Whether `path` names a module this evaluation has already read. It
    /// stays in place for the evaluation even if the file is removed.
    fn read_already(&self, path: &Path) -> bool {
        self.files
            .identity(path)
            .is_ok_and(|identity| self.sources.contains_key(&identity))
    }

    fn module(&mut self, path: &Path) -> Result<String> {
        if let Some(relative) = self.served.relative(path) {
            return self
                .served
                .get(&relative)
                .map(str::to_owned)
                .ok_or_else(|| not_found(path));
        }
        let identity = self.files.identity(path)?;
        if let Some(source) = self.sources.get(&identity) {
            return Ok(source.clone());
        }
        let bytes = self
            .files
            .read(&identity)?
            .ok_or_else(|| not_found(&identity))?;
        let source = String::from_utf8(bytes).map_err(|_| not_utf8(&identity))?;
        let copy = self.served.is_copy(&source);
        validate(&self.files, &source, &identity, copy)?;
        self.sources.insert(identity, source.clone());
        Ok(source)
    }

    fn bytes(&self, path: &Path) -> Result<Vec<u8>> {
        if let Some(relative) = self.served.relative(path) {
            return self
                .served
                .get(&relative)
                .map(|source| source.as_bytes().to_vec())
                .ok_or_else(|| not_found(path));
        }
        self.files.read(path)?.ok_or_else(|| not_found(path))
    }

    /// The metadata of what `path` names, `None` when it names nothing.
    fn metadata(&self, path: &Path) -> Result<Option<std::fs::Metadata>> {
        self.files
            .open(path)?
            .map(|file| {
                file.metadata()
                    .map_err(|error| Error::Io(path.into(), error))
            })
            .transpose()
    }
}

/// Refuse a module that imports, amends or extends anything but `pkl:`
/// modules, `modulepath:` modules and local paths beneath the roots, that
/// searches with a glob or an ancestor (`...`) reference, or that declares a
/// [`reserved`] name. The check covers every reference and declaration in the
/// text, whether evaluation would reach it or not. A `copy` of a served module
/// declares the schema's own helpers, which replace nothing.
fn validate(files: &Confined, source: &str, path: &Path, copy: bool) -> Result<()> {
    let name = path.display().to_string();
    let tokens = pklr::lexer::lex_named(source, &name)?;
    pklr::parser::parse_named(&tokens, source, &name)?;
    if !copy {
        reserved::check(&tokens, &name)?;
    }
    let references = pklr::parser::collect_imports(&tokens);
    if has_glob_import(&tokens) || references.iter().any(|uri| uri.starts_with("...")) {
        return Err(Error::Eval(
            "module globs and ancestor searches are unavailable".into(),
        ));
    }
    for uri in &references {
        // `modulepath:` imports are served by the evaluator's module path,
        // whose directories are confined roots too.
        if builtin(uri) || uri.starts_with("modulepath:/") {
            continue;
        }
        if uri.contains(':') {
            return Err(Error::Eval(
                "module imports must be local module paths".into(),
            ));
        }
        let parent = path.parent().unwrap_or(Path::new("/"));
        files.identity(&parent.join(uri))?;
    }
    Ok(())
}

/// Whether the tokens hold an `import*`, also inside a string interpolation.
pub(super) fn has_glob_import(tokens: &[Token]) -> bool {
    tokens.iter().any(|token| match &token.kind {
        TokenKind::KwImportStar => true,
        TokenKind::InterpolatedString(parts) => parts
            .iter()
            .any(|part| matches!(part, StringPart::Tokens(nested) if has_glob_import(nested))),
        _ => false,
    })
}

fn builtin(uri: &str) -> bool {
    uri.strip_prefix("pkl:").is_some_and(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

fn not_utf8(path: &Path) -> Error {
    Error::Io(
        path.into(),
        std::io::Error::new(std::io::ErrorKind::InvalidData, "not UTF-8"),
    )
}

impl EvalCapabilities for Resources {
    fn read_to_string(&mut self, path: &Path) -> Result<String> {
        let result = self.module(path);
        self.denial.note(result)
    }

    fn read_bytes(&mut self, path: &Path) -> Result<Vec<u8>> {
        let result = self.bytes(path);
        self.denial.note(result)
    }

    fn path_exists(&mut self, path: &Path) -> Result<bool> {
        if let Some(relative) = self.served.relative(path) {
            return Ok(self.served.contains(&relative));
        }
        if self.read_already(path) {
            return Ok(true);
        }
        let result = self.metadata(path).map(|found| found.is_some());
        self.denial.note(result)
    }

    fn is_file(&mut self, path: &Path) -> Result<bool> {
        if let Some(relative) = self.served.relative(path) {
            return Ok(self.served.get(&relative).is_some());
        }
        if self.read_already(path) {
            return Ok(true);
        }
        let result = self
            .metadata(path)
            .map(|found| found.is_some_and(|metadata| metadata.is_file()));
        self.denial.note(result)
    }

    /// Names a path and reads nothing, so a refusal here is not a denied read.
    fn canonicalize(&mut self, path: &Path) -> Result<PathBuf> {
        if self.served.relative(path).is_some() {
            return Ok(normalize(path));
        }
        self.files.identity(path)
    }

    fn create_dir_all(&mut self, _: &Path) -> Result<()> {
        self.denial.note(Err(refused("Writing files")))
    }

    fn write_atomic(&mut self, _: &Path, _: &[u8]) -> Result<()> {
        self.denial.note(Err(refused("Writing files")))
    }

    fn remove_file(&mut self, _: &Path) -> Result<()> {
        self.denial.note(Err(refused("Removing files")))
    }

    fn read_env(&mut self, _: &str) -> Result<Option<String>> {
        Ok(None)
    }

    fn fetch_text(&mut self, url: &str) -> Result<String> {
        self.denial
            .note(Err(refused(&format!("Network access (`{url}`)"))))
    }

    fn fetch_bytes(&mut self, url: &str) -> Result<Vec<u8>> {
        self.denial
            .note(Err(refused(&format!("Network access (`{url}`)"))))
    }

    fn temp_dir(&mut self, _: &str) -> Result<PathBuf> {
        self.denial.note(Err(refused("A temporary directory")))
    }

    /// Globs (`import*`, `read*`) are unavailable: listing by pathname could
    /// not be tied to the pinned root descriptors.
    fn glob(&mut self, base: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
        self.denial.note(Err(refused(&format!(
            "The glob `{pattern}` in `{}`",
            base.display()
        ))))
    }
}
