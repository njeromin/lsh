use std::{env, io, path::PathBuf};

use lsh_syntax::{paths, print_error};

use crate::{
    eval::{Evaluator, value::Value},
    io::IoCtx,
};

pub fn pwd<R: io::Read, W: io::Write, WE: io::Write>(
    eval: &mut Evaluator,
    ctx: &mut IoCtx<R, W, WE>,
    args: Vec<String>,
) -> i32 {
    let mut physical = false;

    for arg in args {
        match arg.as_str() {
            "-L" => physical = false,
            "-P" => physical = true,
            other => {
                print_error(&mut ctx.err, &format!("pwd: invalid option: {other}"));
                return 1;
            }
        }
    }

    let path = if physical {
        match env::current_dir() {
            Ok(cwd) => paths::strip_verbatim_prefix(cwd.canonicalize().unwrap_or(cwd))
                .to_string_lossy()
                .into_owned(),
            Err(e) => {
                print_error(&mut ctx.err, &format!("pwd: {e}"));
                return 1;
            }
        }
    } else if let Some(Value::String(pwd_var)) = eval.get_var(0, "PWD")
        && !pwd_var.is_empty()
    {
        pwd_var.clone()
    } else if let Ok(pwd_env) = env::var("PWD")
        && !pwd_env.is_empty()
    {
        pwd_env
    } else {
        paths::strip_verbatim_prefix(env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .to_string_lossy()
            .into_owned()
    };

    if let Err(e) = writeln!(ctx.out, "{path}")
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        print_error(&mut ctx.err, &format!("pwd: {e}"));
        return 1;
    }

    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{IoCtx, IoStreamMode};
    use std::io::Cursor;

    #[test]
    fn pwd_prints_logical_and_physical_paths() {
        let mut eval = Evaluator::new().with_globals();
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
        assert_eq!(pwd(&mut eval, &mut io, vec![]), 0);
        let logical = String::from_utf8(out.into_inner()).unwrap();
        assert!(!logical.trim().is_empty());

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
        assert_eq!(pwd(&mut eval, &mut io2, vec!["-P".to_string()]), 0);
        let physical = String::from_utf8(out2.into_inner()).unwrap();
        assert!(!physical.trim().is_empty());
    }
}
