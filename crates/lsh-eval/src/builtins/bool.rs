use std::io;

use crate::{eval::Evaluator, io::IoCtx};

pub fn true_cmd<R: io::Read, W: io::Write, WE: io::Write>(
    _eval: &mut Evaluator,
    _ctx: &mut IoCtx<R, W, WE>,
    _args: Vec<String>,
) -> i32 {
    0
}

pub fn false_cmd<R: io::Read, W: io::Write, WE: io::Write>(
    _eval: &mut Evaluator,
    _ctx: &mut IoCtx<R, W, WE>,
    _args: Vec<String>,
) -> i32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{IoCtx, IoStreamMode};
    use std::io::Cursor;

    #[test]
    fn true_and_false_exit_codes() {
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
        assert_eq!(true_cmd(&mut eval, &mut io, vec![]), 0);
        assert_eq!(false_cmd(&mut eval, &mut io, vec![]), 1);
    }
}
