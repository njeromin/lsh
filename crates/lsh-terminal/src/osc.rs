use std::{
    borrow::Cow,
    fmt::Write as _,
    io,
    io::{IsTerminal, Write},
    path::Path,
};

pub struct Osc133PromptHighlighter {
    enabled: bool,
}

impl Osc133PromptHighlighter {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn reset_prompt_marks(&self) {}

    pub fn format_prompt<'a>(&self, prompt: &'a str) -> Cow<'a, str> {
        if !self.enabled {
            return Cow::Borrowed(prompt);
        }

        let (leading_newlines, rest) = match prompt.find(|c| c != '\n' && c != '\r') {
            Some(idx) => prompt.split_at(idx),
            None => ("", prompt),
        };

        if rest.contains('\n') {
            let multiline_marked = rest.replace('\n', "\n\x1b]133;A;k=s\x07");
            Cow::Owned(format!(
                "{leading_newlines}\x1b]133;A\x07{multiline_marked}\x1b]133;B\x07"
            ))
        } else {
            Cow::Owned(format!(
                "{leading_newlines}\x1b]133;A\x07{rest}\x1b]133;B\x07"
            ))
        }
    }
}

pub fn enabled() -> bool {
    io::stdout().is_terminal()
}

pub fn write_133(marker: &str) {
    if !enabled() {
        return;
    }

    let mut stdout = io::stdout();
    let _ = write!(stdout, "\x1b]133;{marker}\x07");
    let _ = stdout.flush();
}

/// Percent-encodes a path according to RFC 8089 URI requirements for file URIs.
pub fn percent_encode_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for &byte in path.as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(byte as char);
            }
            _ => {
                let _ = write!(encoded, "%{byte:02X}");
            }
        }
    }
    encoded
}

fn format_7_cwd_from_abs(abs_str: &str, hostname: &str) -> String {
    let without_verbatim = abs_str
        .strip_prefix(r"\\?\UNC\")
        .map(|unc| format!("//{unc}"))
        .or_else(|| {
            abs_str
                .strip_prefix(r"\\?\")
                .filter(|rest| {
                    let bytes = rest.as_bytes();
                    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
                })
                .map(str::to_string)
        })
        .unwrap_or_else(|| abs_str.to_string());

    let normalized = without_verbatim.replace('\\', "/");
    let uri_path = if normalized.starts_with('/') {
        normalized
    } else {
        format!("/{normalized}")
    };

    let bytes = uri_path.as_bytes();
    let encoded_path = if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        format!("{}{}", &uri_path[..3], percent_encode_path(&uri_path[3..]))
    } else {
        percent_encode_path(&uri_path)
    };

    let mut clean_hostname: String = hostname.chars().filter(|c| !c.is_control()).collect();
    if clean_hostname.is_empty() {
        clean_hostname = "localhost".to_string();
    }
    format!("\x1b]7;file://{clean_hostname}{encoded_path}\x07")
}

/// Formats an OSC 7 working directory reporting escape sequence.
pub fn format_7_cwd(path: &Path, hostname: &str) -> Option<String> {
    let abs_path = std::path::absolute(path).ok()?;
    let path_str = abs_path.to_str()?;
    Some(format_7_cwd_from_abs(path_str, hostname))
}

pub fn write_7_cwd(path: &Path) {
    if !enabled() {
        return;
    }

    let hostname = lsh_sys::get_hostname().unwrap_or_else(|| "localhost".to_string());
    write_7_cwd_with_host(path, &hostname);
}

pub fn write_7_cwd_with_host(path: &Path, hostname: &str) {
    if !enabled() {
        return;
    }

    let Some(sequence) = format_7_cwd(path, hostname) else {
        return;
    };

    let mut stdout = io::stdout();
    let _ = write!(stdout, "{sequence}");
    let _ = stdout.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_prompt_wrapped_with_osc133_marks() {
        let highlighter = Osc133PromptHighlighter::new(true);
        let prompt = "❯ ";
        let formatted = highlighter.format_prompt(prompt);
        assert_eq!(formatted, "\x1b]133;A\x07❯ \x1b]133;B\x07");
    }

    #[test]
    fn leading_newlines_emitted_before_osc133_a_mark() {
        let highlighter = Osc133PromptHighlighter::new(true);
        let prompt = "\n/path/to/cwd\n❯ ";
        let formatted = highlighter.format_prompt(prompt);
        assert_eq!(
            formatted,
            "\n\x1b]133;A\x07/path/to/cwd\n\x1b]133;A;k=s\x07❯ \x1b]133;B\x07"
        );
    }

    #[test]
    fn disabled_highlighter_returns_borrowed_prompt_unchanged() {
        let highlighter = Osc133PromptHighlighter::new(false);
        let prompt = "\n❯ ";
        let formatted = highlighter.format_prompt(prompt);
        assert_eq!(formatted, prompt);
    }

    #[test]
    fn test_format_7_cwd() {
        assert_eq!(
            format_7_cwd_from_abs("/tmp/test_dir", "myhost"),
            "\x1b]7;file://myhost/tmp/test_dir\x07"
        );
        #[cfg(unix)]
        {
            let path = Path::new("/tmp/test_dir");
            let formatted = format_7_cwd(path, "myhost").unwrap();
            assert_eq!(formatted, "\x1b]7;file://myhost/tmp/test_dir\x07");
        }
        #[cfg(windows)]
        {
            let formatted = format_7_cwd(&std::env::temp_dir(), "myhost").unwrap();
            assert!(formatted.starts_with("\x1b]7;file://myhost/"));
            assert!(formatted.ends_with('\x07'));
            assert!(!formatted.contains('\\'));
        }
    }

    #[test]
    fn test_format_7_cwd_with_spaces_and_special_chars() {
        assert_eq!(
            format_7_cwd_from_abs("/tmp/my dir#special", "myhost"),
            "\x1b]7;file://myhost/tmp/my%20dir%23special\x07"
        );
    }

    #[test]
    fn test_format_7_cwd_empty_hostname_defaults_to_localhost() {
        assert_eq!(
            format_7_cwd_from_abs("/tmp/test", ""),
            "\x1b]7;file://localhost/tmp/test\x07"
        );
    }

    #[test]
    fn test_format_7_cwd_windows_drive_and_verbatim_paths() {
        assert_eq!(
            format_7_cwd_from_abs(r"C:\Users\my user\dev", "myhost"),
            "\x1b]7;file://myhost/C:/Users/my%20user/dev\x07"
        );
        assert_eq!(
            format_7_cwd_from_abs(r"\\?\C:\tmp\sub", "myhost"),
            "\x1b]7;file://myhost/C:/tmp/sub\x07"
        );
    }
}
