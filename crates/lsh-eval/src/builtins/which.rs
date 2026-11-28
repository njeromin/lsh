use std::io;

use lsh_syntax::print_error;

use crate::{builtins, eval::Evaluator, io::IoCtx};

pub fn which<R: io::Read, W: io::Write, WE: io::Write>(
    eval: &mut Evaluator,
    ctx: &mut IoCtx<R, W, WE>,
    args: Vec<String>,
) -> i32 {
    if args.is_empty() {
        print_error(&mut ctx.err, "which: at least one command name is required");
        return 1;
    }

    let mut status = 0;

    for target in args {
        if let Some(alias_val) = eval.get_aliases().get(&target) {
            let _ = writeln!(ctx.out, "{target}: aliased to {alias_val}");
        } else if builtins::lookup(&target).is_some() {
            let _ = writeln!(ctx.out, "{target}: lsh built-in command");
        } else if let Ok(path) = which::which(&target) {
            let _ = writeln!(ctx.out, "{}", path.display());
        } else {
            print_error(&mut ctx.err, &format!("which: no {target} in PATH"));
            status = 1;
        }
    }

    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{IoCtx, IoStreamMode};
    use std::io::Cursor;

    #[test]
    fn which_resolves_builtins_aliases_and_missing() {
        let mut eval = Evaluator::new();
        eval.set_alias("ll".to_string(), "ls -l".to_string());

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
        assert_eq!(
            which(
                &mut eval,
                &mut io,
                vec!["ll".to_string(), "echo".to_string()]
            ),
            0
        );
        let text = String::from_utf8(out.into_inner()).unwrap();
        assert!(text.contains("ll: aliased to ls -l"));
        assert!(text.contains("echo: lsh built-in command"));

        let mut r2 = Cursor::new(Vec::new());
        let mut out2 = Cursor::new(Vec::new());
        let mut err2 = Cursor::new(Vec::new());
        let mut io2 = IoCtx {
            input: &mut r2,
            out: &mut out2,
            err: &mut err2,
            input_mode: IoStreamMode::Pipe,
            out_mode: IoStreamMode::Pipe,
            err_mode: IoStreamMode::Pipe,
        };
        assert_eq!(
            which(
                &mut eval,
                &mut io2,
                vec!["definitely_nonexistent_cmd_xyz_123".to_string()]
            ),
            1
        );
    }
}
