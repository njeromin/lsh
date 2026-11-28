use std::path::PathBuf;

use dirs;

#[cfg(any(windows, test))]
fn strip_verbatim_prefix_str(raw: &str) -> Option<String> {
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        return Some(format!(r"\\{unc}"));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Some(rest.to_string());
        }
    }
    None
}

/// Removes the Windows `\\?\` or `\\?\UNC\` verbatim prefix introduced by `Path::canonicalize`.
pub fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(raw) = path.to_str()
        && let Some(stripped) = strip_verbatim_prefix_str(raw)
    {
        return PathBuf::from(stripped);
    }
    path
}

pub fn expand_path(path: PathBuf) -> PathBuf {
    let mut expanded_path = expand_tilde(path);

    // Normalize the path to remove any redundant components.
    expanded_path = expanded_path.canonicalize().unwrap_or(expanded_path);

    strip_verbatim_prefix(expanded_path)
}

pub fn expand_tilde(path: PathBuf) -> PathBuf {
    let mut expanded_path = path;

    // Expand the home directory if it starts with '~'.
    if let Some(stripped) = expanded_path.to_str().and_then(|s| s.strip_prefix('~'))
        && let Some(home_dir) = dirs::home_dir()
    {
        if stripped.is_empty() {
            expanded_path = home_dir;
        } else if stripped.starts_with('/') || stripped.starts_with('\\') {
            // `PathBuf::join` discards the left side if the right side is absolute.
            // For `~/foo` or `~\foo`, strip leading separators so it stays relative to home.
            let rel = stripped.trim_start_matches(['/', '\\']);
            expanded_path = home_dir.join(rel);
        }
    }

    expanded_path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_tilde_with_forward_and_backslashes() {
        let Some(home) = dirs::home_dir() else {
            return;
        };
        assert_eq!(expand_tilde(PathBuf::from("~")), home);
        assert_eq!(expand_tilde(PathBuf::from("~/foo")), home.join("foo"));
        assert_eq!(expand_tilde(PathBuf::from(r"~\foo")), home.join("foo"));
        assert_eq!(
            expand_tilde(PathBuf::from("~other")),
            PathBuf::from("~other")
        );
    }

    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(
            strip_verbatim_prefix_str(r"\\?\C:\Users\alice"),
            Some(r"C:\Users\alice".to_string())
        );
        assert_eq!(
            strip_verbatim_prefix_str(r"\\?\UNC\server\share\dir"),
            Some(r"\\server\share\dir".to_string())
        );
        assert_eq!(strip_verbatim_prefix_str(r"C:\Users\alice"), None);
    }
}
