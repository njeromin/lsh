use std::io;

use lsh_syntax::print_error;
use lsh_sys::signals::{SIGTERM, is_terminating_signal, parse_signal};

#[cfg(unix)]
use crate::jobs::JobState;
use crate::{eval::Evaluator, io::IoCtx};

pub fn kill<R: io::Read, W: io::Write, WE: io::Write>(
    eval: &mut Evaluator,
    ctx: &mut IoCtx<R, W, WE>,
    args: Vec<String>,
) -> i32 {
    if args.is_empty() {
        print_error(
            &mut ctx.err,
            "kill: usage: kill [-s sigspec | -signum] pid | jobspec ...",
        );
        return 1;
    }

    let mut sig = SIGTERM;
    let mut targets = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        if arg == "-l" {
            let _ = writeln!(
                ctx.out,
                " 1) SIGHUP   2) SIGINT   3) SIGQUIT  6) SIGABRT  9) SIGKILL\n\
                 10) SIGUSR1 12) SIGUSR2 13) SIGPIPE 14) SIGALRM 15) SIGTERM\n\
                 18) SIGCONT 19) SIGSTOP 20) SIGTSTP 21) SIGTTIN 22) SIGTTOU"
            );
            return 0;
        } else if arg == "-s" {
            i += 1;
            if i >= args.len() {
                print_error(&mut ctx.err, "kill: -s requires an argument");
                return 1;
            }
            if let Some(s) = parse_signal(&args[i]) {
                sig = s;
            } else {
                print_error(&mut ctx.err, &format!("kill: invalid signal: {}", args[i]));
                return 1;
            }
        } else if let Some(second_ch) = arg.chars().nth(1)
            && arg.starts_with('-')
            && !second_ch.is_ascii_digit()
            && let Some(parsed) = parse_signal(arg)
        {
            sig = parsed;
        } else if let Some(rest) = arg.strip_prefix('-')
            && !rest.is_empty()
            && let Ok(parsed) = rest.parse::<i32>()
            && targets.is_empty()
        {
            sig = parsed;
        } else {
            targets.push(arg.clone());
        }
        i += 1;
    }

    if targets.is_empty() {
        print_error(&mut ctx.err, "kill: not enough arguments");
        return 1;
    }

    let mut exit_code = 0;

    for target in targets {
        // Check if target is a job spec
        if target.starts_with('%')
            || (eval.job_manager.find_by_spec(&target).is_ok() && target.parse::<i32>().is_err())
        {
            match eval.job_manager.find_by_spec(&target) {
                Ok(job_id) => {
                    #[cfg(unix)]
                    {
                        let Some(job) = eval.job_manager.get_job(job_id) else {
                            print_error(&mut ctx.err, &format!("kill: job {job_id} not found"));
                            exit_code = 1;
                            continue;
                        };
                        let pgid = job.pgid;
                        let was_stopped = matches!(job.state, JobState::Stopped(_));

                        unsafe {
                            let ret = libc::killpg(pgid, sig);
                            if ret != 0 {
                                // Fallback to sending to individual pids
                                for &pid in &job.pids {
                                    libc::kill(pid, sig);
                                }
                            }
                            // If job was stopped and we sent a terminating signal,
                            // wake it with SIGCONT so it can receive the signal and die
                            if was_stopped && is_terminating_signal(sig) {
                                libc::killpg(pgid, libc::SIGCONT);
                                for &pid in &job.pids {
                                    libc::kill(pid, libc::SIGCONT);
                                }
                            }
                        }
                    }

                    #[cfg(not(unix))]
                    {
                        let Some(job_mut) = eval.job_manager.get_job_mut(job_id) else {
                            print_error(&mut ctx.err, &format!("kill: job {job_id} not found"));
                            exit_code = 1;
                            continue;
                        };

                        if sig == 0 {
                            continue;
                        } else if is_terminating_signal(sig) {
                            if !job_mut.children.is_empty() {
                                for child in &mut job_mut.children {
                                    if let Err(err) = child.kill()
                                        && err.kind() != io::ErrorKind::InvalidInput
                                    {
                                        print_error(
                                            &mut ctx.err,
                                            &format!("kill: ({}) - {err}", child.id()),
                                        );
                                        exit_code = 1;
                                    }
                                }
                            } else {
                                for &pid in &job_mut.pids {
                                    if let Err(err) = lsh_sys::signals::send_signal(pid, sig) {
                                        print_error(
                                            &mut ctx.err,
                                            &format!("kill: ({pid}) - {err}"),
                                        );
                                        exit_code = 1;
                                    }
                                }
                            }
                        } else {
                            print_error(
                                &mut ctx.err,
                                &format!("kill: signal {sig} is not supported on Windows"),
                            );
                            exit_code = 1;
                        }
                    }
                }
                Err(e) => {
                    print_error(&mut ctx.err, &format!("kill: {e}"));
                    exit_code = 1;
                }
            }
        } else if let Ok(pid) = target.parse::<i32>() {
            #[cfg(unix)]
            {
                let was_stopped = eval
                    .job_manager
                    .find_by_pid_mut(pid)
                    .is_some_and(|j| matches!(j.state, JobState::Stopped(_)))
                    || eval
                        .job_manager
                        .find_by_pgid(pid.abs())
                        .is_some_and(|j| matches!(j.state, JobState::Stopped(_)));

                unsafe {
                    let res = if pid < 0 {
                        libc::killpg(-pid, sig)
                    } else {
                        libc::kill(pid, sig)
                    };
                    if res != 0 {
                        let err = io::Error::last_os_error();
                        print_error(&mut ctx.err, &format!("kill: ({pid}) - {err}"));
                        exit_code = 1;
                    } else if was_stopped && is_terminating_signal(sig) {
                        if pid < 0 {
                            libc::killpg(-pid, libc::SIGCONT);
                        } else {
                            libc::kill(pid, libc::SIGCONT);
                        }
                    }
                }
            }

            #[cfg(not(unix))]
            if let Err(err) = lsh_sys::signals::send_signal(pid, sig) {
                print_error(&mut ctx.err, &format!("kill: ({pid}) - {err}"));
                exit_code = 1;
            }
        } else {
            print_error(
                &mut ctx.err,
                &format!("kill: {target}: arguments must be process or job IDs"),
            );
            exit_code = 1;
        }
    }

    // Immediately reap any children that terminated
    eval.reap_and_notify_jobs(&mut ctx.err);

    exit_code
}
