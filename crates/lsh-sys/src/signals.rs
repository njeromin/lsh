use std::io::IsTerminal;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

static INTERRUPT_FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
static IS_INTERACTIVE: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
pub const SIGHUP: i32 = libc::SIGHUP;
#[cfg(not(unix))]
pub const SIGHUP: i32 = 1;

#[cfg(unix)]
pub const SIGINT: i32 = libc::SIGINT;
#[cfg(not(unix))]
pub const SIGINT: i32 = 2;

#[cfg(unix)]
pub const SIGQUIT: i32 = libc::SIGQUIT;
#[cfg(not(unix))]
pub const SIGQUIT: i32 = 3;

#[cfg(unix)]
pub const SIGILL: i32 = libc::SIGILL;
#[cfg(not(unix))]
pub const SIGILL: i32 = 4;

#[cfg(unix)]
pub const SIGTRAP: i32 = libc::SIGTRAP;
#[cfg(not(unix))]
pub const SIGTRAP: i32 = 5;

#[cfg(unix)]
pub const SIGABRT: i32 = libc::SIGABRT;
#[cfg(not(unix))]
pub const SIGABRT: i32 = 6;

#[cfg(unix)]
pub const SIGBUS: i32 = libc::SIGBUS;
#[cfg(not(unix))]
pub const SIGBUS: i32 = 7;

#[cfg(unix)]
pub const SIGFPE: i32 = libc::SIGFPE;
#[cfg(not(unix))]
pub const SIGFPE: i32 = 8;

#[cfg(unix)]
pub const SIGKILL: i32 = libc::SIGKILL;
#[cfg(not(unix))]
pub const SIGKILL: i32 = 9;

#[cfg(unix)]
pub const SIGUSR1: i32 = libc::SIGUSR1;
#[cfg(not(unix))]
pub const SIGUSR1: i32 = 10;

#[cfg(unix)]
pub const SIGSEGV: i32 = libc::SIGSEGV;
#[cfg(not(unix))]
pub const SIGSEGV: i32 = 11;

#[cfg(unix)]
pub const SIGUSR2: i32 = libc::SIGUSR2;
#[cfg(not(unix))]
pub const SIGUSR2: i32 = 12;

#[cfg(unix)]
pub const SIGPIPE: i32 = libc::SIGPIPE;
#[cfg(not(unix))]
pub const SIGPIPE: i32 = 13;

#[cfg(unix)]
pub const SIGALRM: i32 = libc::SIGALRM;
#[cfg(not(unix))]
pub const SIGALRM: i32 = 14;

#[cfg(unix)]
pub const SIGTERM: i32 = libc::SIGTERM;
#[cfg(not(unix))]
pub const SIGTERM: i32 = 15;

#[cfg(unix)]
pub const SIGCHLD: i32 = libc::SIGCHLD;
#[cfg(not(unix))]
pub const SIGCHLD: i32 = 17;

#[cfg(unix)]
pub const SIGCONT: i32 = libc::SIGCONT;
#[cfg(not(unix))]
pub const SIGCONT: i32 = 18;

#[cfg(unix)]
pub const SIGSTOP: i32 = libc::SIGSTOP;
#[cfg(not(unix))]
pub const SIGSTOP: i32 = 19;

#[cfg(unix)]
pub const SIGTSTP: i32 = libc::SIGTSTP;
#[cfg(not(unix))]
pub const SIGTSTP: i32 = 20;

#[cfg(unix)]
pub const SIGTTIN: i32 = libc::SIGTTIN;
#[cfg(not(unix))]
pub const SIGTTIN: i32 = 21;

#[cfg(unix)]
pub const SIGTTOU: i32 = libc::SIGTTOU;
#[cfg(not(unix))]
pub const SIGTTOU: i32 = 22;

pub const STATUS_SIGINT: i32 = 128 + SIGINT;

pub const fn signal_exit_code(sig: i32) -> i32 {
    128 + sig
}

/// Parses a signal number or symbolic name (with optional `-` / `SIG` prefix).
pub fn parse_signal(s: &str) -> Option<i32> {
    let clean = s
        .trim()
        .trim_start_matches('-')
        .trim_start_matches("SIG")
        .trim_start_matches("sig");

    if let Ok(num) = clean.parse::<i32>() {
        return Some(num);
    }

    match clean.to_ascii_uppercase().as_str() {
        "HUP" => Some(SIGHUP),
        "INT" => Some(SIGINT),
        "QUIT" => Some(SIGQUIT),
        "ILL" => Some(SIGILL),
        "TRAP" => Some(SIGTRAP),
        "ABRT" => Some(SIGABRT),
        "BUS" => Some(SIGBUS),
        "FPE" => Some(SIGFPE),
        "KILL" => Some(SIGKILL),
        "USR1" => Some(SIGUSR1),
        "SEGV" => Some(SIGSEGV),
        "USR2" => Some(SIGUSR2),
        "PIPE" => Some(SIGPIPE),
        "ALRM" => Some(SIGALRM),
        "TERM" => Some(SIGTERM),
        "CONT" => Some(SIGCONT),
        "STOP" => Some(SIGSTOP),
        "TSTP" => Some(SIGTSTP),
        "TTIN" => Some(SIGTTIN),
        "TTOU" => Some(SIGTTOU),
        "CHLD" => Some(SIGCHLD),
        _ => None,
    }
}

pub const fn is_terminating_signal(sig: i32) -> bool {
    sig == SIGTERM || sig == SIGKILL || sig == SIGINT || sig == SIGHUP || sig == SIGQUIT
}

pub const fn is_stop_signal(sig: i32) -> bool {
    sig == SIGTSTP || sig == SIGSTOP
}

pub fn get_interrupt_flag() -> Arc<AtomicBool> {
    INTERRUPT_FLAG
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone()
}

pub fn is_interrupted() -> bool {
    get_interrupt_flag().load(Ordering::Relaxed)
}

pub fn check_and_reset_interrupted() -> bool {
    get_interrupt_flag().swap(false, Ordering::Relaxed)
}

pub fn set_interrupted() {
    get_interrupt_flag().store(true, Ordering::Relaxed);
}

pub fn reset_interrupted() {
    get_interrupt_flag().store(false, Ordering::Relaxed);
}

pub fn is_interactive_session() -> bool {
    IS_INTERACTIVE.load(Ordering::Relaxed)
}

pub fn is_interactive_tty() -> bool {
    is_interactive_session() && std::io::stdin().is_terminal()
}

/// Initializes UTF-8 and virtual terminal ANSI escape processing on supported console handles.
pub fn init_console_output() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Globalization::CP_UTF8;
        use windows_sys::Win32::System::Console::{
            ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE,
            STD_OUTPUT_HANDLE, SetConsoleCP, SetConsoleMode, SetConsoleOutputCP,
        };

        unsafe {
            SetConsoleOutputCP(CP_UTF8);
            SetConsoleCP(CP_UTF8);

            for std_handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                let handle = GetStdHandle(std_handle);
                if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                    let mut mode = 0u32;
                    if GetConsoleMode(handle, &mut mode) != 0 {
                        let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn windows_ctrl_handler(ctrl_type: u32) -> windows_sys::core::BOOL {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};

    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => {
            set_interrupted();
            1
        }
        _ => 0,
    }
}

pub fn init_interactive_terminal() {
    IS_INTERACTIVE.store(true, Ordering::Relaxed);

    #[cfg(unix)]
    {
        let flag = get_interrupt_flag();
        let _ = signal_hook::flag::register(signal_hook::consts::SIGINT, flag);

        unsafe {
            // Ignore background terminal signals so tcsetpgrp does not suspend the shell.
            libc::signal(libc::SIGTTOU, libc::SIG_IGN);
            libc::signal(libc::SIGTTIN, libc::SIG_IGN);
            libc::signal(libc::SIGTSTP, libc::SIG_IGN);

            if libc::isatty(libc::STDIN_FILENO) == 1 {
                let shell_pgid = libc::getpgrp();
                libc::tcsetpgrp(libc::STDIN_FILENO, shell_pgid);
                save_shell_termios();
            }
        }
    }

    #[cfg(windows)]
    {
        use std::sync::Once;
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

        static CTRL_HANDLER_INIT: Once = Once::new();
        init_console_output();
        CTRL_HANDLER_INIT.call_once(|| unsafe {
            let _ = SetConsoleCtrlHandler(Some(windows_ctrl_handler), 1);
        });
    }
}

/// Sends a signal (or terminates/probes a process on Windows).
pub fn send_signal(pid: i32, sig: i32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let res = unsafe {
            if pid < 0 {
                libc::killpg(-pid, sig)
            } else {
                libc::kill(pid, sig)
            }
        };
        if res == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
        };

        if pid <= 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "process group signaling by negative PID is not supported on Windows",
            ));
        }

        if sig == 0 {
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            unsafe {
                CloseHandle(handle);
            }
            return Ok(());
        }

        if is_terminating_signal(sig) {
            let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid as u32) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let res = unsafe { TerminateProcess(handle, signal_exit_code(sig) as u32) };
            let err = if res == 0 {
                Some(std::io::Error::last_os_error())
            } else {
                None
            };
            unsafe {
                CloseHandle(handle);
            }
            return match err {
                Some(e) => Err(e),
                None => Ok(()),
            };
        }

        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            format!("signal {sig} is not supported on Windows"),
        ))
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = (pid, sig);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "signaling processes is not supported on this platform",
        ))
    }
}

#[cfg(unix)]
static SHELL_TERMIOS: OnceLock<libc::termios> = OnceLock::new();

#[cfg(unix)]
pub fn save_shell_termios() {
    if is_interactive_tty() {
        let mut tmodes = std::mem::MaybeUninit::uninit();
        let ret = unsafe { libc::tcgetattr(libc::STDIN_FILENO, tmodes.as_mut_ptr()) };
        if ret == 0 {
            let _ = SHELL_TERMIOS.set(unsafe { tmodes.assume_init() });
        }
    }
}

#[cfg(not(unix))]
pub fn save_shell_termios() {}

#[cfg(unix)]
pub fn restore_shell_termios() {
    if let Some(tmodes) = SHELL_TERMIOS.get() {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSADRAIN, tmodes);
        }
    }
}

#[cfg(not(unix))]
pub fn restore_shell_termios() {}

#[cfg(unix)]
pub fn get_terminal_attributes() -> Option<libc::termios> {
    if is_interactive_tty() {
        let mut tmodes = std::mem::MaybeUninit::uninit();
        let ret = unsafe { libc::tcgetattr(libc::STDIN_FILENO, tmodes.as_mut_ptr()) };
        if ret == 0 {
            return Some(unsafe { tmodes.assume_init() });
        }
    }
    None
}

#[cfg(not(unix))]
pub fn get_terminal_attributes() -> Option<()> {
    None
}

#[cfg(unix)]
pub fn set_terminal_attributes(tmodes: &libc::termios) {
    unsafe {
        libc::tcsetattr(libc::STDIN_FILENO, libc::TCSADRAIN, tmodes);
    }
}

#[cfg(not(unix))]
pub fn set_terminal_attributes(_tmodes: &()) {}

pub fn reset_child_signals_pre_exec() -> std::io::Result<()> {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGTSTP, libc::SIG_DFL);
        libc::signal(libc::SIGTTIN, libc::SIG_DFL);
        libc::signal(libc::SIGTTOU, libc::SIG_DFL);
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStatus {
    Exited(i32),
    Signaled(i32),
    Stopped(i32),
    Continued,
    StillRunning,
}

pub fn wait_pid_status(pid: i32, flags: i32) -> Result<(i32, ProcessStatus), std::io::Error> {
    #[cfg(unix)]
    {
        let mut status: i32 = 0;
        let res = unsafe { libc::waitpid(pid, &mut status, flags) };
        if res < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if res == 0 {
            return Ok((0, ProcessStatus::StillRunning));
        }

        if libc::WIFEXITED(status) {
            Ok((res, ProcessStatus::Exited(libc::WEXITSTATUS(status))))
        } else if libc::WIFSIGNALED(status) {
            Ok((res, ProcessStatus::Signaled(libc::WTERMSIG(status))))
        } else if libc::WIFSTOPPED(status) {
            Ok((res, ProcessStatus::Stopped(libc::WSTOPSIG(status))))
        } else if libc::WIFCONTINUED(status) {
            Ok((res, ProcessStatus::Continued))
        } else {
            Ok((res, ProcessStatus::Exited(1)))
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (pid, flags);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "waitpid is only supported on Unix",
        ))
    }
}

/// RAII guard that temporarily gives controlling terminal foreground ownership (tcsetpgrp)
/// to a child process group, restoring ownership back to the shell process group when dropped.
pub struct TerminalForegroundGuard {
    #[cfg(unix)]
    active: bool,
    #[cfg(unix)]
    shell_pgid: i32,
}

impl TerminalForegroundGuard {
    pub fn give_to_pgid(pgid: i32) -> Self {
        #[cfg(unix)]
        {
            if is_interactive_tty() && pgid > 0 {
                let shell_pgid = unsafe { libc::getpgrp() };
                unsafe {
                    libc::tcsetpgrp(libc::STDIN_FILENO, pgid);
                }
                Self {
                    active: true,
                    shell_pgid,
                }
            } else {
                Self {
                    active: false,
                    shell_pgid: 0,
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = pgid;
            Self {}
        }
    }

    pub fn inactive() -> Self {
        #[cfg(unix)]
        {
            Self {
                active: false,
                shell_pgid: 0,
            }
        }
        #[cfg(not(unix))]
        {
            Self {}
        }
    }
}

impl Drop for TerminalForegroundGuard {
    fn drop(&mut self) {
        #[cfg(unix)]
        if self.active {
            unsafe {
                libc::tcsetpgrp(libc::STDIN_FILENO, self.shell_pgid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupt_flag_set_and_reset() {
        reset_interrupted();
        assert!(!is_interrupted());

        set_interrupted();
        assert!(is_interrupted());

        assert!(check_and_reset_interrupted());
        assert!(!is_interrupted());
    }

    #[test]
    fn signal_exit_code_calculation() {
        assert_eq!(STATUS_SIGINT, 130);
        assert_eq!(signal_exit_code(2), 130);
        assert_eq!(signal_exit_code(9), 137);
        assert_eq!(signal_exit_code(15), 143);
    }

    #[test]
    fn parses_numeric_and_symbolic_signals() {
        assert_eq!(parse_signal("9"), Some(9));
        assert_eq!(parse_signal("-15"), Some(15));
        assert_eq!(parse_signal("TERM"), Some(SIGTERM));
        assert_eq!(parse_signal("-SIGKILL"), Some(SIGKILL));
        assert_eq!(parse_signal("sigint"), Some(SIGINT));
        assert_eq!(parse_signal("STOP"), Some(SIGSTOP));
        assert_eq!(parse_signal("UNKNOWN_SIG"), None);
    }

    #[test]
    fn classifies_terminating_and_stop_signals() {
        assert!(is_terminating_signal(SIGTERM));
        assert!(is_terminating_signal(SIGKILL));
        assert!(is_terminating_signal(SIGINT));
        assert!(is_terminating_signal(SIGHUP));
        assert!(is_terminating_signal(SIGQUIT));
        assert!(!is_terminating_signal(SIGSTOP));
        assert!(!is_terminating_signal(SIGUSR1));

        assert!(is_stop_signal(SIGSTOP));
        assert!(is_stop_signal(SIGTSTP));
        assert!(!is_stop_signal(SIGTERM));
    }
}
