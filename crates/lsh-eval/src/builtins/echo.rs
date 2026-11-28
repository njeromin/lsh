use std::io;

use crate::{eval::Evaluator, io::IoCtx};

fn decode_escapes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('0') => out.push('\0'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn echo<R: io::Read, W: io::Write, WE: io::Write>(
    _eval: &mut Evaluator,
    ctx: &mut IoCtx<R, W, WE>,
    args: Vec<String>,
) -> i32 {
    let mut no_newline = false;
    let mut interpret_escapes = false;
    let mut idx = 0;

    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--" {
            idx += 1;
            break;
        }
        if let Some(flags) = arg.strip_prefix('-')
            && !flags.is_empty()
            && flags.chars().all(|c| matches!(c, 'n' | 'e' | 'E'))
        {
            for ch in flags.chars() {
                match ch {
                    'n' => no_newline = true,
                    'e' => interpret_escapes = true,
                    'E' => interpret_escapes = false,
                    _ => {}
                }
            }
            idx += 1;
        } else {
            break;
        }
    }

    let mut output = String::new();
    for (i, arg) in args[idx..].iter().enumerate() {
        if i > 0 {
            output.push(' ');
        }
        if interpret_escapes {
            output.push_str(&decode_escapes(arg));
        } else {
            output.push_str(arg);
        }
    }

    if !no_newline {
        output.push('\n');
    }

    let _ = ctx.out.write_all(output.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{IoCtx, IoStreamMode};
    use std::io::Cursor;

    fn run_echo(args: Vec<&str>) -> String {
        let mut eval = Evaluator::new();
        let mut r = Cursor::new(Vec::new());
        let mut out = Cursor::new(Vec::new());
        let mut err = Cursor::new(Vec::new());
        let mut io = IoCtx {
            input: &mut r,
            out: &mut out,
            err: &mut err,
            input_mode: IoStreamMode::Pipe,
            out_mode: IoStreamMode::Pipe,
            err_mode: IoStreamMode::Pipe,
        };
        let code = echo(
            &mut eval,
            &mut io,
            args.into_iter().map(str::to_string).collect(),
        );
        assert_eq!(code, 0);
        String::from_utf8(out.into_inner()).unwrap()
    }

    #[test]
    fn echo_basic_and_flags() {
        assert_eq!(run_echo(vec!["hello", "world"]), "hello world\n");
        assert_eq!(run_echo(vec!["-n", "hello"]), "hello");
        assert_eq!(run_echo(vec!["-e", "a\\nb\\tc\\\\d"]), "a\nb\tc\\d\n");
        assert_eq!(run_echo(vec!["-ne", "x\\ny"]), "x\ny");
        assert_eq!(run_echo(vec!["--flag=[val]"]), "--flag=[val]\n");
        assert_eq!(run_echo(vec!["--", "-n", "hi"]), "-n hi\n");
    }
}
