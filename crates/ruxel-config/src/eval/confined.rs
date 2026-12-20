//! File access confined to pinned directories.
//!
//! Every module import and `file:` resource read is resolved beneath a root
//! directory that was opened once. Each path component is opened relative to
//! its parent descriptor with `O_NOFOLLOW`, so `..`, absolute paths, and
//! symlinks (including one swapped in while evaluation runs) cannot reach a
//! file outside the roots.

use pklr::lexer::{StringPart, Token, TokenKind};
use pklr::{Error, EvalCapabilities, Result};
use rustix::fs::{Mode, OFlags};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{Arc, OnceLock},
};

/// A directory pinned by descriptor, with the absolute path that names it.
#[derive(Debug)]
pub(crate) struct Root {
    /// The canonical name of the directory.
    path: PathBuf,
    /// The spelling the caller gave, normalized, when it differs from `path`
    /// but names the same directory (for example `/var/...` for
    /// `/private/var/...`), so absolute paths written that way still match.
    alias: Option<PathBuf>,
    directory: File,
}

/// Flags for a directory descriptor used only to resolve names beneath it.
/// They need search (execute) permission, not read permission, so an
/// execute-only directory can still hold readable modules.
pub(super) fn search_flags() -> OFlags {
    let flags = OFlags::CLOEXEC | OFlags::DIRECTORY;
    #[cfg(target_os = "linux")]
    {
        flags | OFlags::PATH
    }
    #[cfg(target_vendor = "apple")]
    {
        flags | OFlags::from_bits_retain(libc::O_SEARCH.cast_unsigned())
    }
    #[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
    {
        flags | OFlags::RDONLY
    }
}

impl Root {
    /// Open the directory `path` names now (following symlinks in it).
    pub(crate) fn open(path: &Path) -> std::io::Result<Self> {
        let directory = rustix::fs::open(path, search_flags(), Mode::empty())?;
        Self::verified(path, directory.into())
    }

    /// Name a directory that was just opened through `path`. The canonical
    /// name is checked against the descriptor (device and inode), so a
    /// rename, or a symlink followed by `..`, cannot pair the descriptor
    /// with another directory's name.
    pub(super) fn verified(path: &Path, directory: File) -> std::io::Result<Self> {
        let opened = rustix::fs::fstat(&directory)?;
        if rustix::fs::FileType::from_raw_mode(opened.st_mode) != rustix::fs::FileType::Directory {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "root is not a directory",
            ));
        }
        let canonical = std::fs::canonicalize(path)?;
        let named = rustix::fs::stat(&canonical)?;
        if (named.st_dev, named.st_ino) != (opened.st_dev, opened.st_ino) {
            return Err(std::io::Error::other(format!(
                "{} changed while it was opened",
                canonical.display()
            )));
        }
        // Keep the given spelling, lexically normalized, when it names the
        // same directory; `link/..` normalizes to a different one and is
        // dropped.
        let alias = Some(normalize(&std::path::absolute(path)?))
            .filter(|alias| *alias != canonical)
            .filter(|alias| std::fs::canonicalize(alias).is_ok_and(|named| named == canonical));
        Ok(Self {
            path: canonical,
            alias,
            directory,
        })
    }

    /// Use a directory pinned earlier as the root logically named `path`.
    /// The descriptor stays authoritative even if `path` now names another
    /// directory; the name only resolves module identities.
    pub(super) fn pinned(path: &Path, directory: File) -> std::io::Result<Self> {
        let opened = rustix::fs::fstat(&directory)?;
        if rustix::fs::FileType::from_raw_mode(opened.st_mode) != rustix::fs::FileType::Directory {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "root is not a directory",
            ));
        }
        Ok(Self {
            path: normalize(&std::path::absolute(path)?),
            alias: None,
            directory,
        })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self {
            path: self.path.clone(),
            alias: self.alias.clone(),
            directory: self.directory.try_clone()?,
        })
    }

    /// `path` relative to this root, with `.` and `..` resolved lexically.
    /// `None` when it is not beneath the root.
    fn relative(&self, path: &Path) -> Option<PathBuf> {
        let mut relative = PathBuf::new();
        let inside = path
            .strip_prefix(&self.path)
            .ok()
            .or_else(|| path.strip_prefix(self.alias.as_ref()?).ok())?;
        for component in inside.components() {
            match component {
                Component::Normal(name) => relative.push(name),
                Component::CurDir => {}
                Component::ParentDir if relative.pop() => {}
                _ => return None,
            }
        }
        Some(relative)
    }
}

/// The roots one evaluation may read from.
#[derive(Debug)]
pub(crate) struct Confined {
    roots: Vec<Root>,
}

impl Confined {
    pub(crate) fn new(roots: Vec<Root>) -> Self {
        Self { roots }
    }

    /// The most specific root containing `path`, so a module path directory
    /// inside the root directory is read through its own descriptor.
    fn find(&self, path: &Path) -> Option<(&Root, PathBuf)> {
        self.roots
            .iter()
            .filter_map(|root| root.relative(path).map(|relative| (root, relative)))
            // On a tie the earlier root wins: the root directory's descriptor
            // over a module path entry that names the same directory.
            .rev()
            .max_by_key(|(root, _)| root.path.components().count())
    }

    /// The root that contains `path`, and `path` relative to it.
    fn locate(&self, path: &Path) -> Result<(&Root, PathBuf)> {
        // Normalize first, so a `..` detour (`/config/x/../lib`) is matched
        // against the most specific root. Nothing outside the roots is ever
        // resolved or touched: a path matches only a root's canonical name
        // or the spelling it was given.
        self.find(&normalize(path))
            .ok_or_else(|| self.refusal(path))
    }

    fn refusal(&self, path: &Path) -> Error {
        let roots = self
            .roots
            .iter()
            .map(|root| format!("`{}`", root.path.display()))
            .collect::<Vec<_>>()
            .join(", ");
        Error::Eval(format!(
            "Refusing to read `{}` because it is outside the configuration root ({roots}); pass a wider --root-dir if this file belongs to the configuration.",
            path.display()
        ))
    }

    /// The absolute name `path` has beneath its root.
    pub(super) fn identity(&self, path: &Path) -> Result<PathBuf> {
        let (root, relative) = self.locate(path)?;
        Ok(root.path.join(relative))
    }

    /// Open `path` beneath its root without following any symlink. `None`
    /// when it does not exist.
    pub(super) fn open(&self, path: &Path) -> Result<Option<File>> {
        let (root, relative) = self.locate(path)?;
        let mut current = root
            .directory
            .try_clone()
            .map_err(|error| Error::Io(path.into(), error))?;
        let mut components = relative.components().peekable();
        while let Some(component) = components.next() {
            let Component::Normal(name) = component else {
                return Err(self.refusal(path));
            };
            let flags = if components.peek().is_some() {
                search_flags() | OFlags::NOFOLLOW
            } else {
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
            };
            current = match rustix::fs::openat(&current, name, flags, Mode::empty()) {
                Ok(opened) => opened.into(),
                Err(rustix::io::Errno::NOENT) => return Ok(None),
                // A symlink fails as ELOOP, EMLINK or, where a directory was
                // required, ENOTDIR; tell it apart from a missing directory.
                Err(
                    error @ (rustix::io::Errno::NOTDIR
                    | rustix::io::Errno::LOOP
                    | rustix::io::Errno::MLINK),
                ) => {
                    let link =
                        rustix::fs::statat(&current, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)
                            .is_ok_and(|stat| {
                                rustix::fs::FileType::from_raw_mode(stat.st_mode)
                                    == rustix::fs::FileType::Symlink
                            });
                    if link {
                        return Err(Error::Eval(format!(
                            "Refusing to read `{}` because it passes through a symlink inside the configuration root.",
                            path.display()
                        )));
                    }
                    if error == rustix::io::Errno::NOTDIR {
                        return Ok(None);
                    }
                    return Err(Error::Io(path.into(), error.into()));
                }
                Err(error) => return Err(Error::Io(path.into(), error.into())),
            };
        }
        Ok(Some(current))
    }

    /// Read a regular file beneath its root. `None` when it does not exist.
    pub(super) fn read(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        let Some(mut file) = self.open(path)? else {
            return Ok(None);
        };
        let metadata = file
            .metadata()
            .map_err(|error| Error::Io(path.into(), error))?;
        if !metadata.is_file() {
            return Err(Error::Eval(format!(
                "`{}` is not a regular file",
                path.display()
            )));
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|error| Error::Io(path.into(), error))?;
        Ok(Some(bytes))
    }
}

/// `path` with `.` and `..` resolved lexically, as roots and candidates are
/// compared.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normal.pop();
            }
            Component::CurDir => {}
            other => normal.push(other),
        }
    }
    normal
}

fn not_found(path: &Path) -> Error {
    Error::Io(path.into(), std::io::ErrorKind::NotFound.into())
}

fn refused(what: &str) -> Error {
    Error::Eval(format!(
        "{what} is not available while evaluating Ruxel configuration"
    ))
}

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
        validate(&self.files, &source, &identity)?;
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
/// modules, `modulepath:` modules and local paths beneath the roots, or that
/// searches with a glob or an ancestor (`...`) reference. The check covers
/// every reference in the text, whether evaluation would reach it or not.
fn validate(files: &Confined, source: &str, path: &Path) -> Result<()> {
    let name = path.display().to_string();
    let tokens = pklr::lexer::lex_named(source, &name)?;
    pklr::parser::parse_named(&tokens, source, &name)?;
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

#[cfg(test)]
mod tests;
