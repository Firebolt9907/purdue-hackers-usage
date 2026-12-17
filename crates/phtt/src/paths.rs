use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const APP_DIR: &str = "phtokentracker";

/// Every file the collector owns. Agent histories are never under here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub state_dir: PathBuf,
    /// Set when `--config-dir` or `PHTT_HOME` chose the location, so the service is
    /// installed with the same override.
    pub overridden: bool,
}

impl Paths {
    pub fn resolve(override_dir: Option<&Path>) -> Result<Paths> {
        if let Some(dir) = override_dir {
            let dir = absolute(dir)?;
            return Ok(Paths {
                config_dir: dir.clone(),
                state_dir: dir,
                overridden: true,
            });
        }
        let config_dir = dirs::config_dir()
            .context("cannot locate the user configuration directory; pass --config-dir")?
            .join(APP_DIR);
        // Only Linux has a separate state directory; macOS and Windows keep state with config.
        let state_dir = dirs::state_dir().map_or_else(|| config_dir.clone(), |d| d.join(APP_DIR));
        Ok(Paths {
            config_dir,
            state_dir,
            overridden: false,
        })
    }

    pub fn under(dir: &Path) -> Paths {
        Paths {
            config_dir: dir.to_path_buf(),
            state_dir: dir.to_path_buf(),
            overridden: true,
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn credentials_file(&self) -> PathBuf {
        self.config_dir.join("credentials.json")
    }

    pub fn state_db(&self) -> PathBuf {
        self.state_dir.join("state.db")
    }

    pub fn log_dir(&self) -> PathBuf {
        self.state_dir.join("logs")
    }
}

fn absolute(dir: &Path) -> Result<PathBuf> {
    if dir.is_absolute() {
        Ok(dir.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(dir))
    }
}

/// Writes through a sibling temp file and a rename, so a crash never leaves a half file.
pub fn write_atomic(path: &Path, contents: &[u8], private: bool) -> Result<()> {
    use std::io::Write;
    let dir = path.parent().context("path has no parent directory")?;
    std::fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if private { 0o600 } else { 0o644 });
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(&tmp)?;
    // `mode` applies only at creation; a leftover temp file keeps its old bits otherwise.
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)?;
    Ok(())
}
