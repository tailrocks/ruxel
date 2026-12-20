use super::confined::{Confined, Root};
use crate::ConfigError;
use pklr::Error;
use rustix::fs::{Mode, OFlags};
use std::{
    fs::File,
    path::Path,
    sync::Arc,
};

/// A template module directory selected once and retained by descriptor.
#[derive(Debug)]
pub struct TemplateRoot(Root);

impl TemplateRoot {
    /// Pin the startup directory. Its final component must not be a symlink.
    ///
    /// # Errors
    /// Returns an IO error if the directory cannot be opened.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let path = std::path::absolute(path)?;
        let directory = rustix::fs::open(
            &path,
            super::confined::search_flags() | OFlags::NOFOLLOW,
            Mode::empty(),
        )?;
        Ok(Self(Root::verified(&path, directory.into())?))
    }

    /// Use an already opened directory as the pinned root.
    ///
    /// The path supplies the logical identity used to resolve module imports;
    /// callers must provide the descriptor for that same directory.
    ///
    /// # Errors
    /// Returns an IO error if the path cannot be made absolute or the descriptor
    /// does not refer to a directory.
    pub fn from_directory(path: &Path, directory: File) -> std::io::Result<Self> {
        Ok(Self(Root::pinned(path, directory)?))
    }

    /// Evaluate a template beneath the pinned root. Its imports and `file:`
    /// resources are confined to the root.
    ///
    /// # Errors
    /// Rejects module traversal, symlinks, globs and nonlocal dependency URIs.
    pub fn evaluate(&self, source: &Path) -> std::result::Result<serde_json::Value, ConfigError> {
        let path = if source.is_absolute() {
            source.to_path_buf()
        } else {
            self.0.path().join(source)
        };
        let result = (|| {
            if path.extension().is_none_or(|extension| extension != "pkl") {
                return Err(Error::Eval("template source must be a Pkl module".into()));
            }
            let root = self
                .0
                .try_clone()
                .map_err(|error| Error::Io(path.clone(), error))?;
            super::evaluate(&path, Arc::new(Confined::new(vec![root])), &[])
        })();
        result.map_err(|error| ConfigError::Pkl {
            module: path,
            message: error.to_string(),
            located: None,
        })
    }
}

#[cfg(test)]
mod tests;
