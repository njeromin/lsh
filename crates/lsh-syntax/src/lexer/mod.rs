use std::{borrow::Cow, char, iter::Peekable, str::CharIndices};

use crate::diagnostics::{Diagnostic, DiagnosticKind};
use crate::lexer::token::{Token, TokenKind};

pub mod token;

type CharIndexedIter<'a> = Peekable<CharIndices<'a>>;

pub fn lex_input(src_id: usize, input: &str) -> Result<Vec<Token<'_>>, Diagnostic> {
    lex_input_internal(src_id, input, false)
}

pub fn lex_input_lenient(src_id: usize, input: &str) -> Vec<Token<'_>> {
    lex_input_internal(src_id, input, true)
        .unwrap_or_else(|_| vec![Token::new(TokenKind::EOF, input.len(), 0)])
}

fn lex_input_internal(
    src_id: usize,
    input: &str,
    lenient: bool,
) -> Result<Vec<Token<'_>>, Diagnostic> {
    let mut tokens = Vec::with_capacity(input.len() / 4 + 2);

    let mut chars: CharIndexedIter = input.char_indices().peekable();

    while let Some((offset, char)) = chars.next() {
        match char {
            '|' => {
                if chars.next_if(|(_, next_char)| next_char == &'|').is_some() {
                    tokens.push(Token::new(TokenKind::Or, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::Pipe, offset, 1));
                }
            }
            '&' => {
                if chars.next_if(|(_, next_char)| next_char == &'&').is_some() {
                    tokens.push(Token::new(TokenKind::And, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::Ampersand, offset, 1));
                }
            }
            ';' => tokens.push(Token::new(TokenKind::Semicolon, offset, 1)),
            ',' => tokens.push(Token::new(TokenKind::Comma, offset, 1)),
            '.' => tokens.push(Token::new(TokenKind::Dot, offset, 1)),
            '=' => {
                if chars.next_if(|(_, next_char)| next_char == &'=').is_some() {
                    tokens.push(Token::new(TokenKind::EqualsEquals, offset, 2));
                } else if chars.next_if(|(_, next_char)| next_char == &'>').is_some() {
                    tokens.push(Token::new(TokenKind::FatArrow, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::Equals, offset, 1));
                }
            }
            '>' => {
                if chars.next_if(|(_, next_char)| next_char == &'=').is_some() {
                    tokens.push(Token::new(TokenKind::GtEquals, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::GreaterThan, offset, 1));
                }
            }
            '<' => {
                if chars.next_if(|(_, next_char)| next_char == &'=').is_some() {
                    tokens.push(Token::new(TokenKind::LtEquals, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::LessThan, offset, 1));
                }
            }
            '!' => {
                if chars.next_if(|(_, next_char)| next_char == &'=').is_some() {
                    tokens.push(Token::new(TokenKind::NotEquals, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::Not, offset, 1));
                }
            }
            '+' => {
                if let Some(next_char) = chars.peek() {
                    match next_char.1 {
                        '=' => {
                            tokens.push(Token::new(TokenKind::PlusEquals, offset, 2));
                            chars.next();
                        }
                        c if is_whitespace(&c) => {
                            tokens.push(Token::new(TokenKind::Plus, offset, 1))
                        }
                        _ => {
                            if lex_identifier(input, &mut tokens, '+', offset, &mut chars).is_none()
                            {
                                tokens.push(Token::new(TokenKind::Plus, offset, 1));
                            }
                        }
                    }
                } else {
                    tokens.push(Token::new(TokenKind::Plus, offset, 1));
                }
            }
            '-' => match chars.peek() {
                Some((_, '>')) => {
                    chars.next();
                    if chars.next_if(|(_, next_char)| next_char == &'>').is_some() {
                        tokens.push(Token::new(TokenKind::ThinArrowAppend, offset, 3));
                    } else {
                        tokens.push(Token::new(TokenKind::ThinArrow, offset, 2));
                    }
                }
                Some((_, '=')) => {
                    tokens.push(Token::new(TokenKind::MinusEquals, offset, 2));
                    chars.next();
                }
                Some((_, c)) if is_whitespace(c) => {
                    tokens.push(Token::new(TokenKind::Minus, offset, 1))
                }
                Some((_, c)) if c.is_ascii_digit() => {
                    if lex_identifier(input, &mut tokens, char, offset, &mut chars).is_none() {
                        tokens.push(Token::new(TokenKind::Minus, offset, 1));
                    }
                }
                Some(_) => {
                    if lex_identifier(input, &mut tokens, '-', offset, &mut chars).is_none() {
                        tokens.push(Token::new(TokenKind::Minus, offset, 1));
                    }
                }
                None => tokens.push(Token::new(TokenKind::Minus, offset, 1)),
            },
            '*' => {
                if chars.next_if(|(_, next_char)| next_char == &'=').is_some() {
                    tokens.push(Token::new(TokenKind::StarEquals, offset, 2));
                } else {
                    tokens.push(Token::new(TokenKind::Star, offset, 1));
                }
            }
            '$' => {
                if let Some(&(_, next_char)) = chars.peek() {
                    if matches!(next_char, '?' | '$' | '!' | '#' | '*' | '@') {
                        let (next_offset, _) = chars.next().unwrap();
                        tokens.push(Token::new(
                            TokenKind::Variable(Cow::Borrowed(
                                &input[next_offset..next_offset + next_char.len_utf8()],
                            )),
                            offset,
                            1 + next_char.len_utf8(),
                        ));
                    } else if next_char == '_' || next_char.is_ascii_alphanumeric() {
                        let (first_offset, first_var_char) = chars
                            .next()
                            .expect("Failed to get starting character of environment variable.");
                        let mut end_offset = first_offset + first_var_char.len_utf8();

                        while let Some(&(var_char_offset, var_char)) = chars.peek() {
                            if var_char == '_' || var_char.is_ascii_alphanumeric() {
                                end_offset = var_char_offset + var_char.len_utf8();
                                chars.next();
                            } else {
                                break;
                            }
                        }

                        tokens.push(Token::new(
                            TokenKind::Variable(Cow::Borrowed(&input[first_offset..end_offset])),
                            offset,
                            end_offset - offset,
                        ));
                    } else if next_char == '(' {
                        tokens.push(Token::new(TokenKind::DollarLeftParen, offset, 2));
                        chars.next();
                    } else if lenient
                        || next_char.is_whitespace()
                        || matches!(
                            next_char,
                            ';' | '|' | '&' | ')' | '}' | ']' | ',' | '/' | '\\' | '"' | '\'' | '='
                        )
                    {
                        tokens.push(Token::new(TokenKind::String(Cow::Borrowed("$")), offset, 1));
                    } else {
                        return Err(Diagnostic::new(
                            DiagnosticKind::LexError,
                            src_id,
                            offset,
                            offset + char.len_utf8() + next_char.len_utf8(),
                            format!("Unexpected token '{next_char}' after '$'."),
                        ));
                    }
                } else {
                    tokens.push(Token::new(TokenKind::String(Cow::Borrowed("$")), offset, 1));
                }
            }
            '/' => match chars.peek().copied().map(|(_, c)| c) {
                Some('=') => {
                    chars.next();
                    tokens.push(Token::new(TokenKind::SlashEquals, offset, 2));
                }
                Some(_) | None => {
                    if lex_identifier(input, &mut tokens, '/', offset, &mut chars).is_none() {
                        tokens.push(Token::new(TokenKind::Slash, offset, 1));
                    }
                }
            },
            '#' => {
                // Skip single-line comments.
                for (comment_offset, comment_char) in chars.by_ref() {
                    if comment_char == '\n' {
                        if chars.peek().is_some_and(|(_, next_char)| *next_char != '}') {
                            tokens.push(Token::new(TokenKind::NewLine, comment_offset, 1));
                        }
                        break;
                    }
                }
            }
            '{' => tokens.push(Token::new(TokenKind::LeftCurly, offset, 1)),
            '}' => tokens.push(Token::new(TokenKind::RightCurly, offset, 1)),
            '(' => tokens.push(Token::new(TokenKind::LeftParen, offset, 1)),
            ')' => tokens.push(Token::new(TokenKind::RightParen, offset, 1)),
            '[' => tokens.push(Token::new(TokenKind::LeftBracket, offset, 1)),
            ']' => tokens.push(Token::new(TokenKind::RightBracket, offset, 1)),
            '\'' => {
                let (string, len) =
                    lex_single_quoted_string(src_id, input, offset, &mut chars, lenient)?;
                tokens.push(Token::new(TokenKind::QuotedString(string), offset, len));
            }
            '"' => {
                let (string, len) =
                    lex_double_quoted_string(src_id, input, offset, &mut chars, lenient)?;
                tokens.push(Token::new(
                    TokenKind::DoubleQuotedString(string),
                    offset,
                    len,
                ));
            }
            '\n' => {
                // Only add newline token if not at end of file, and the next char is not a '}'.
                if chars.peek().is_some_and(|(_, next_char)| *next_char != '}') {
                    tokens.push(Token::new(TokenKind::NewLine, offset, 1));
                }
            }
            '\r' => {
                if chars.next_if(|(_, next_char)| *next_char == '\n').is_some()
                    && chars.peek().is_some_and(|(_, next_char)| *next_char != '}')
                {
                    tokens.push(Token::new(TokenKind::NewLine, offset, 2));
                }
            }
            '\\' => {
                if consume_line_continuation(&mut chars) {
                    continue;
                }
                if let Some((esc_offset, esc_char)) = chars.next() {
                    let ident_string = String::from(esc_char);
                    let end_offset = esc_offset + esc_char.len_utf8();
                    let has_escapes = true;

                    lex_identifier_rest(
                        input,
                        &mut tokens,
                        offset,
                        end_offset,
                        Some(ident_string),
                        has_escapes,
                        &mut chars,
                    );
                } else {
                    tokens.push(Token::new(
                        TokenKind::String(Cow::Borrowed("\\")),
                        offset,
                        1,
                    ));
                }
            }
            _ => {
                if lex_identifier(input, &mut tokens, char, offset, &mut chars).is_some() {
                    continue;
                } else if !is_whitespace(&char) {
                    if lenient {
                        tokens.push(Token::new(
                            TokenKind::String(Cow::Borrowed(
                                &input[offset..offset + char.len_utf8()],
                            )),
                            offset,
                            char.len_utf8(),
                        ));
                    } else {
                        // This is the fallback case so if it is not whitespace, then it is an
                        // unexpected token.
                        return Err(Diagnostic::new(
                            DiagnosticKind::LexError,
                            src_id,
                            offset,
                            offset + char.len_utf8(),
                            format!("Unexpected token '{char}'."),
                        ));
                    }
                }
            }
        }
    }

    tokens.push(Token::new(TokenKind::EOF, input.len(), 0));

    Ok(tokens)
}

fn lex_single_quoted_string<'a>(
    src_id: usize,
    input: &'a str,
    start_offset: usize,
    chars: &mut CharIndexedIter<'a>,
    lenient: bool,
) -> Result<(Cow<'a, str>, usize), Diagnostic> {
    let content_start = start_offset + '\''.len_utf8();
    let mut owned: Option<String> = None;
    let mut closed = false;
    let mut end_offset = content_start;
    let mut content_end = content_start;

    while let Some((offset, str_char)) = chars.next() {
        if str_char == '\'' {
            closed = true;
            end_offset = offset + '\''.len_utf8();
            content_end = offset;
            break;
        }

        if str_char == '\\' {
            let Some((esc_offset, escaped)) = chars.next() else {
                if lenient {
                    let buf =
                        owned.get_or_insert_with(|| String::from(&input[content_start..offset]));
                    buf.push('\\');
                    end_offset = input.len();
                    break;
                }
                return Err(Diagnostic::new(
                    DiagnosticKind::LexError,
                    src_id,
                    offset,
                    offset + '\\'.len_utf8(),
                    "Unterminated escape sequence in string literal.",
                ));
            };

            let buf = owned.get_or_insert_with(|| String::from(&input[content_start..offset]));
            let resolved = resolve_basic_escape(escaped);

            buf.push(resolved);
            end_offset = esc_offset + escaped.len_utf8();
            content_end = end_offset;
            continue;
        }

        if let Some(buf) = &mut owned {
            buf.push(str_char);
        }
        end_offset = offset + str_char.len_utf8();
        content_end = end_offset;
    }

    if !closed {
        if lenient {
            let value = owned.map_or_else(
                || Cow::Borrowed(&input[content_start..input.len()]),
                Cow::Owned,
            );
            return Ok((value, input.len().saturating_sub(start_offset)));
        }
        return Err(Diagnostic::new(
            DiagnosticKind::LexError,
            src_id,
            start_offset,
            input.len(),
            "Unterminated string literal.",
        ));
    }

    let value = owned.map_or_else(
        || Cow::Borrowed(&input[content_start..content_end]),
        Cow::Owned,
    );
    Ok((value, end_offset - start_offset))
}

fn lex_double_quoted_string<'a>(
    src_id: usize,
    input: &'a str,
    start_offset: usize,
    chars: &mut CharIndexedIter<'a>,
    lenient: bool,
) -> Result<(Cow<'a, str>, usize), Diagnostic> {
    let content_start = start_offset + '"'.len_utf8();
    let mut closed = false;
    let mut end_offset = content_start;
    let mut paren_depth = 0usize;
    let mut brace_depth = 0usize;

    while let Some((offset, str_char)) = chars.next() {
        if paren_depth == 0 && brace_depth == 0 && str_char == '"' {
            closed = true;
            end_offset = offset + '"'.len_utf8();
            break;
        }

        if str_char == '\\' {
            if let Some((esc_offset, escaped)) = chars.next() {
                end_offset = esc_offset + escaped.len_utf8();
                continue;
            } else {
                if lenient {
                    end_offset = input.len();
                    break;
                }
                return Err(Diagnostic::new(
                    DiagnosticKind::LexError,
                    src_id,
                    offset,
                    offset + '\\'.len_utf8(),
                    "Unterminated escape sequence in string literal.",
                ));
            }
        }

        // Check for $( and ${
        if str_char == '$' {
            if let Some(&(_, '(')) = chars.peek() {
                chars.next();
                paren_depth += 1;
                end_offset = offset + 2;
                continue;
            } else if let Some(&(_, '{')) = chars.peek() {
                chars.next();
                brace_depth += 1;
                end_offset = offset + 2;
                continue;
            }
        }

        // Inside $(...) or ${...}, handle nested quotes and parens/braces
        if paren_depth > 0 || brace_depth > 0 {
            if str_char == '(' {
                paren_depth += 1;
            } else if str_char == ')' && paren_depth > 0 {
                paren_depth -= 1;
            } else if str_char == '{' {
                brace_depth += 1;
            } else if str_char == '}' && brace_depth > 0 {
                brace_depth -= 1;
            } else if str_char == '"' || str_char == '\'' {
                let quote = str_char;
                while let Some((q_offset, qc)) = chars.next() {
                    if qc == '\\'
                        && let Some((esc_offset, q_esc)) = chars.next()
                    {
                        end_offset = esc_offset + q_esc.len_utf8();
                        continue;
                    }
                    if qc == quote {
                        end_offset = q_offset + quote.len_utf8();
                        break;
                    }
                }
                continue;
            }
        }

        end_offset = offset + str_char.len_utf8();
    }

    if !closed {
        if lenient {
            return Ok((
                Cow::Borrowed(&input[content_start..input.len()]),
                input.len().saturating_sub(start_offset),
            ));
        }
        return Err(Diagnostic::new(
            DiagnosticKind::LexError,
            src_id,
            start_offset,
            input.len(),
            "Unterminated string literal.",
        ));
    }

    Ok((
        Cow::Borrowed(&input[content_start..end_offset - '"'.len_utf8()]),
        end_offset - start_offset,
    ))
}

fn is_ident_char(c: char) -> bool {
    !c.is_whitespace()
        && !matches!(
            c,
            '|' | '&'
                | ';'
                | ','
                | '='
                | '>'
                | '<'
                | '!'
                | '$'
                | '{'
                | '}'
                | '('
                | ')'
                | '['
                | ']'
                | '"'
                | '\''
                | '\\'
        )
}

fn lex_identifier<'a>(
    input: &'a str,
    tokens: &mut Vec<Token<'a>>,
    start_char: char,
    start_offset: usize,
    chars: &mut CharIndexedIter<'a>,
) -> Option<()> {
    if is_ident_char(start_char) {
        let end_offset = start_offset + start_char.len_utf8();
        let has_escapes = false;

        lex_identifier_rest(
            input,
            tokens,
            start_offset,
            end_offset,
            None,
            has_escapes,
            chars,
        );
        return Some(());
    }

    None
}

fn consume_line_continuation(chars: &mut CharIndexedIter) -> bool {
    match chars.peek() {
        Some((_, '\n')) => {
            chars.next();
            true
        }
        Some((_, '\r')) => {
            chars.next();
            if chars.peek().is_some_and(|(_, c)| *c == '\n') {
                chars.next();
            }
            true
        }
        _ => false,
    }
}

pub(crate) fn resolve_basic_escape(escaped: char) -> char {
    match escaped {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        '0' => '\0',
        '\\' => '\\',
        '\'' => '\'',
        other => other,
    }
}

fn lex_identifier_rest<'a>(
    input: &'a str,
    tokens: &mut Vec<Token<'a>>,
    start_offset: usize,
    mut end_offset: usize,
    mut owned: Option<String>,
    mut has_escapes: bool,
    chars: &mut CharIndexedIter<'a>,
) {
    while let Some(&(peek_offset, peek_char)) = chars.peek() {
        if peek_char == '\\' {
            let buf = owned.get_or_insert_with(|| String::from(&input[start_offset..peek_offset]));
            chars.next(); // Consume '\\'
            has_escapes = true;
            if consume_line_continuation(chars) {
                continue;
            }
            if let Some((esc_offset, esc_char)) = chars.next() {
                buf.push(esc_char);
                end_offset = esc_offset + esc_char.len_utf8();
                continue;
            }
            buf.push('\\');
            end_offset = peek_offset + 1;
            break;
        }

        if is_ident_char(peek_char) {
            let (char_offset, c) = chars.next().unwrap();
            if let Some(buf) = &mut owned {
                buf.push(c);
            }
            end_offset = char_offset + c.len_utf8();
        } else {
            break;
        }
    }

    let ident = owned.map_or_else(
        || Cow::Borrowed(&input[start_offset..end_offset]),
        Cow::Owned,
    );

    push_identifier_or_number(
        tokens,
        ident,
        start_offset,
        end_offset - start_offset,
        has_escapes,
    );
}

fn push_identifier_or_number<'a>(
    tokens: &mut Vec<Token<'a>>,
    ident_string: Cow<'a, str>,
    offset: usize,
    len: usize,
    has_escapes: bool,
) {
    if !has_escapes {
        if ident_string == "/" {
            tokens.push(Token::new(TokenKind::Slash, offset, len));
            return;
        }

        if ident_string == "+" {
            tokens.push(Token::new(TokenKind::Plus, offset, len));
            return;
        }

        if ident_string == "-" {
            tokens.push(Token::new(TokenKind::Minus, offset, len));
            return;
        }

        if let Some(keyword_kind) = match_keyword(&ident_string) {
            tokens.push(Token::new(keyword_kind, offset, len));
            return;
        }

        let is_numeric = ident_string
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-');
        if is_numeric && let Ok(num) = ident_string.parse::<f64>() {
            tokens.push(Token::new(TokenKind::Number(num), offset, len));
            return;
        }
    }

    tokens.push(Token::new(TokenKind::String(ident_string), offset, len));
}

fn is_whitespace(char: &char) -> bool {
    matches!(char, ' ' | '\n' | '\t' | '\r')
}

fn match_keyword(keyword: &str) -> Option<TokenKind<'static>> {
    match keyword {
        "let" => Some(TokenKind::Let),
        "if" => Some(TokenKind::If),
        "else" => Some(TokenKind::Else),
        "while" => Some(TokenKind::While),
        "for" => Some(TokenKind::For),
        "in" => Some(TokenKind::In),
        "break" => Some(TokenKind::Break),
        "continue" => Some(TokenKind::Continue),
        "fn" => Some(TokenKind::Fn),
        "typeof" => Some(TokenKind::TypeOf),
        "return" => Some(TokenKind::Return),
        "true" => Some(TokenKind::Bool(true)),
        "false" => Some(TokenKind::Bool(false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token_kinds(input: &str) -> Vec<TokenKind<'_>> {
        lex_input(0, input)
            .expect("lexer should succeed in test")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    #[test]
    fn lexes_regular_command_tokens() {
        let kinds = token_kinds("echo hello world");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "hello"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "world"));
        assert!(matches!(&kinds[3], TokenKind::EOF));
    }

    #[test]
    fn lexes_pipeline_command_tokens() {
        let kinds = token_kinds("cat file.txt | grep txt");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "cat"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "file.txt"));
        assert!(matches!(&kinds[2], TokenKind::Pipe));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "grep"));
        assert!(matches!(&kinds[4], TokenKind::String(s) if s == "txt"));
    }

    #[test]
    fn keeps_colons_inside_command_path_tokens() {
        let kinds = token_kinds("cat /sys/bus/pci/devices/0000:64:00.0/power/runtime_status");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "cat"));
        assert!(
            matches!(&kinds[1], TokenKind::String(s) if s == "/sys/bus/pci/devices/0000:64:00.0/power/runtime_status")
        );
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn lexes_colon_as_string_token() {
        let kinds = token_kinds("echo :");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == ":"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn lexes_command_substitution_tokens() {
        let kinds = token_kinds("echo $(cat /etc/hosts)");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::DollarLeftParen));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "cat"));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "/etc/hosts"));
        assert!(matches!(&kinds[4], TokenKind::RightParen));
    }

    #[test]
    fn hash_starts_comment() {
        let kinds = token_kinds("echo hello # this is a comment");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "hello"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn double_slash_is_not_a_comment() {
        let kinds = token_kinds("echo https://example.com");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "https://example.com"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn leading_hash_comment_does_not_lex_comment_text() {
        let kinds = token_kinds("# If this is a comment\necho ok");

        assert!(matches!(&kinds[0], TokenKind::NewLine));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "ok"));
        assert!(matches!(&kinds[3], TokenKind::EOF));
    }

    #[test]
    fn inline_comment_preserves_newline_separator() {
        let kinds = token_kinds("echo a # comment\necho b");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "a"));
        assert!(matches!(&kinds[2], TokenKind::NewLine));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[4], TokenKind::String(s) if s == "b"));
        assert!(matches!(&kinds[5], TokenKind::EOF));
    }

    #[test]
    fn keeps_star_inside_word_when_unspaced() {
        let kinds = token_kinds("echo a*b");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "a*b"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn decodes_common_string_escapes() {
        let kinds = token_kinds("echo \"line1\\nline2\\t\\\\\"");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(
            matches!(&kinds[1], TokenKind::DoubleQuotedString(s) if s == "line1\\nline2\\t\\\\")
        );
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn decodes_single_quoted_escape_sequences_too() {
        let kinds = token_kinds("echo 'a\\nb\\\\c'");

        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::QuotedString(s) if s == "a\nb\\c"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }

    #[test]
    fn lexes_fat_arrow_for_fat_arrow() {
        let kinds = token_kinds("x => x");
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "x"));
        assert!(matches!(&kinds[1], TokenKind::FatArrow));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "x"));
    }

    #[test]
    fn lexes_thin_arrow_for_thin_arrow() {
        let kinds = token_kinds("a -> b");
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "a"));
        assert!(matches!(&kinds[1], TokenKind::ThinArrow));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "b"));
    }

    #[test]
    fn lexes_escaped_spaces_in_bare_words() {
        let tokens = lex_input(0, "cd My\\ Documents").expect("lex succeeds");
        assert_eq!(tokens.len(), 3);
        assert!(matches!(&tokens[0].kind, TokenKind::String(s) if s == "cd"));
        assert_eq!(tokens[0].offset, 0);
        assert_eq!(tokens[0].len, 2);

        assert!(matches!(&tokens[1].kind, TokenKind::String(s) if s == "My Documents"));
        assert_eq!(tokens[1].offset, 3);
        assert_eq!(tokens[1].len, 13);
        assert!(matches!(&tokens[2].kind, TokenKind::EOF));
    }

    #[test]
    fn lexes_escaped_special_characters_in_bare_words() {
        let kinds = token_kinds("find . -exec echo {} \\;");
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "find"));
        assert!(matches!(&kinds[1], TokenKind::Dot));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "-exec"));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[4], TokenKind::LeftCurly));
        assert!(matches!(&kinds[5], TokenKind::RightCurly));
        assert!(matches!(&kinds[6], TokenKind::String(s) if s == ";"));
        assert!(matches!(&kinds[7], TokenKind::EOF));
    }

    #[test]
    fn lexes_escaped_variable_and_comment_and_quotes() {
        let kinds = token_kinds("echo \\$FOO \\#tag \\\"hello\\\" foo\\\\bar");
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "$FOO"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "#tag"));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "\"hello\""));
        assert!(matches!(&kinds[4], TokenKind::String(s) if s == "foo\\bar"));
    }

    #[test]
    fn lexes_escaped_keywords_and_numbers_as_strings() {
        let kinds = token_kinds("\\let \\123 \\true");
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "let"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "123"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "true"));
    }

    #[test]
    fn lexes_line_continuation() {
        let kinds = token_kinds("echo hello \\\n world");
        assert_eq!(kinds.len(), 4);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "hello"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "world"));
        assert!(matches!(&kinds[3], TokenKind::EOF));
    }

    #[test]
    fn lexes_line_continuation_with_crlf() {
        let kinds = token_kinds("echo hello \\\r\n world");
        assert_eq!(kinds.len(), 4);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "hello"));
        assert!(matches!(&kinds[2], TokenKind::String(s) if s == "world"));
        assert!(matches!(&kinds[3], TokenKind::EOF));
    }

    #[test]
    fn lexes_line_continuation_inside_word() {
        let kinds = token_kinds("hel\\\nlo");
        assert_eq!(kinds.len(), 2);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "hello"));
        assert!(matches!(&kinds[1], TokenKind::EOF));
    }

    #[test]
    fn lexes_bare_dollar() {
        let kinds = token_kinds("echo $");
        assert_eq!(kinds.len(), 3);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "$"));
        assert!(matches!(&kinds[2], TokenKind::EOF));

        let kinds_space = token_kinds("echo $ foo");
        assert_eq!(kinds_space.len(), 4);
        assert!(matches!(&kinds_space[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds_space[1], TokenKind::String(s) if s == "$"));
        assert!(matches!(&kinds_space[2], TokenKind::String(s) if s == "foo"));
        assert!(matches!(&kinds_space[3], TokenKind::EOF));
    }

    #[test]
    fn lexes_special_variables() {
        let kinds = token_kinds("echo $? $$ $! $# $* $@");
        assert_eq!(kinds.len(), 8);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::Variable(s) if s == "?"));
        assert!(matches!(&kinds[2], TokenKind::Variable(s) if s == "$"));
        assert!(matches!(&kinds[3], TokenKind::Variable(s) if s == "!"));
        assert!(matches!(&kinds[4], TokenKind::Variable(s) if s == "#"));
        assert!(matches!(&kinds[5], TokenKind::Variable(s) if s == "*"));
        assert!(matches!(&kinds[6], TokenKind::Variable(s) if s == "@"));
        assert!(matches!(&kinds[7], TokenKind::EOF));
    }

    #[test]
    fn lexes_append_redirection_tokens() {
        let kinds = token_kinds("echo a ->> b");
        assert_eq!(kinds.len(), 5);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "a"));
        assert!(matches!(&kinds[2], TokenKind::ThinArrowAppend));
        assert!(matches!(&kinds[3], TokenKind::String(s) if s == "b"));
        assert!(matches!(&kinds[4], TokenKind::EOF));
    }

    #[test]
    fn lenient_lexer_handles_unclosed_quotes() {
        let tokens = lex_input_lenient(0, "echo \"hello");
        assert_eq!(tokens.len(), 3);
        assert!(matches!(&tokens[0].kind, TokenKind::String(s) if s == "echo"));
        assert!(matches!(&tokens[1].kind, TokenKind::DoubleQuotedString(s) if s == "hello"));
        assert!(matches!(&tokens[2].kind, TokenKind::EOF));

        let single_tokens = lex_input_lenient(0, "echo 'world");
        assert_eq!(single_tokens.len(), 3);
        assert!(matches!(&single_tokens[0].kind, TokenKind::String(s) if s == "echo"));
        assert!(matches!(&single_tokens[1].kind, TokenKind::QuotedString(s) if s == "world"));
        assert!(matches!(&single_tokens[2].kind, TokenKind::EOF));
    }

    #[test]
    fn lexes_plus_and_minus_symmetrically_in_identifiers() {
        let minus_kinds = token_kinds("chmod -x file");
        assert_eq!(minus_kinds.len(), 4);
        assert!(matches!(&minus_kinds[0], TokenKind::String(s) if s == "chmod"));
        assert!(matches!(&minus_kinds[1], TokenKind::String(s) if s == "-x"));
        assert!(matches!(&minus_kinds[2], TokenKind::String(s) if s == "file"));
        assert!(matches!(&minus_kinds[3], TokenKind::EOF));

        let plus_kinds = token_kinds("chmod +x file");
        assert_eq!(plus_kinds.len(), 4);
        assert!(matches!(&plus_kinds[0], TokenKind::String(s) if s == "chmod"));
        assert!(matches!(&plus_kinds[1], TokenKind::String(s) if s == "+x"));
        assert!(matches!(&plus_kinds[2], TokenKind::String(s) if s == "file"));
        assert!(matches!(&plus_kinds[3], TokenKind::EOF));

        let cpp_kinds = token_kinds("c++ main.cpp");
        assert_eq!(cpp_kinds.len(), 3);
        assert!(matches!(&cpp_kinds[0], TokenKind::String(s) if s == "c++"));
        assert!(matches!(&cpp_kinds[1], TokenKind::String(s) if s == "main.cpp"));
        assert!(matches!(&cpp_kinds[2], TokenKind::EOF));

        let tail_kinds = token_kinds("tail +1 file");
        assert_eq!(tail_kinds.len(), 4);
        assert!(matches!(&tail_kinds[0], TokenKind::String(s) if s == "tail"));
        assert!(matches!(&tail_kinds[1], TokenKind::String(s) if s == "+1"));
        assert!(matches!(&tail_kinds[2], TokenKind::String(s) if s == "file"));
        assert!(matches!(&tail_kinds[3], TokenKind::EOF));

        let expr_plus = token_kinds("1 + 2");
        assert_eq!(expr_plus.len(), 4);
        assert!(matches!(&expr_plus[0], TokenKind::Number(n) if *n == 1.0));
        assert!(matches!(&expr_plus[1], TokenKind::Plus));
        assert!(matches!(&expr_plus[2], TokenKind::Number(n) if *n == 2.0));
        assert!(matches!(&expr_plus[3], TokenKind::EOF));

        let expr_minus = token_kinds("1 - 2");
        assert_eq!(expr_minus.len(), 4);
        assert!(matches!(&expr_minus[0], TokenKind::Number(n) if *n == 1.0));
        assert!(matches!(&expr_minus[1], TokenKind::Minus));
        assert!(matches!(&expr_minus[2], TokenKind::Number(n) if *n == 2.0));
        assert!(matches!(&expr_minus[3], TokenKind::EOF));
    }

    #[test]
    fn borrows_unescaped_tokens_and_allocates_only_for_escapes() {
        let kinds = token_kinds("echo $PATH $? 'plain' \"hi\\n$x\" foo\\ bar \\let 'a\\nb'");

        assert!(matches!(
            &kinds[0],
            TokenKind::String(Cow::Borrowed("echo"))
        ));
        assert!(matches!(
            &kinds[1],
            TokenKind::Variable(Cow::Borrowed("PATH"))
        ));
        assert!(matches!(&kinds[2], TokenKind::Variable(Cow::Borrowed("?"))));
        assert!(matches!(
            &kinds[3],
            TokenKind::QuotedString(Cow::Borrowed("plain"))
        ));
        assert!(matches!(
            &kinds[4],
            TokenKind::DoubleQuotedString(Cow::Borrowed("hi\\n$x"))
        ));
        assert!(matches!(&kinds[5], TokenKind::String(Cow::Owned(s)) if s == "foo bar"));
        assert!(matches!(&kinds[6], TokenKind::String(Cow::Owned(s)) if s == "let"));
        assert!(matches!(&kinds[7], TokenKind::QuotedString(Cow::Owned(s)) if s == "a\nb"));
        assert!(matches!(&kinds[8], TokenKind::EOF));
    }

    #[test]
    fn lexes_crlf_scripts_comments_and_blocks() {
        let kinds = token_kinds("let x = 1\r\n# comment\r\nif true {\r\necho $x\r\n}\r\n");
        assert!(matches!(&kinds[0], TokenKind::Let));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "x"));
        assert!(matches!(&kinds[2], TokenKind::Equals));
        assert!(matches!(&kinds[3], TokenKind::Number(n) if *n == 1.0));
        assert!(matches!(&kinds[4], TokenKind::NewLine));
        assert!(matches!(&kinds[5], TokenKind::NewLine));
        assert!(matches!(&kinds[6], TokenKind::If));
        assert!(matches!(&kinds[7], TokenKind::Bool(true)));
        assert!(matches!(&kinds[8], TokenKind::LeftCurly));
        assert!(matches!(&kinds[9], TokenKind::NewLine));
        assert!(matches!(&kinds[10], TokenKind::String(s) if s == "echo"));
        assert!(matches!(&kinds[11], TokenKind::Variable(s) if s == "x"));
        assert!(matches!(&kinds[12], TokenKind::RightCurly));
        assert!(matches!(&kinds[13], TokenKind::EOF));
    }

    #[test]
    fn lexes_windows_forward_slash_drive_paths() {
        let kinds = token_kinds("cd C:/Users/alice/dev");
        assert_eq!(kinds.len(), 3);
        assert!(matches!(&kinds[0], TokenKind::String(s) if s == "cd"));
        assert!(matches!(&kinds[1], TokenKind::String(s) if s == "C:/Users/alice/dev"));
        assert!(matches!(&kinds[2], TokenKind::EOF));
    }
}
