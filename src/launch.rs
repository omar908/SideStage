//! Launch presentation only; recovery and window-management policy live elsewhere.
use windows_sys::Win32::{
    System::Console::{AttachConsole, ATTACH_PARENT_PROCESS},
    UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Interactive,
    Command,
    Background,
}
impl Mode {
    pub fn from_argument(argument: Option<&str>) -> Self {
        match argument {
            None | Some("--demo" | "--apply-update") => Self::Interactive,
            Some("--guard" | "--test-worker" | "--startup" | "--register-startup") => {
                Self::Background
            }
            Some(_) => Self::Command,
        }
    }
}

/// Explicit commands may reuse an existing terminal; never allocate a new one.
pub fn attach_console(mode: Mode) {
    if mode == Mode::Command {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

pub fn report_error(mode: Mode, error: &str) {
    if mode != Mode::Interactive {
        eprintln!("SideStage: {error}");
    } else {
        // A GUI launch has no stderr destination. Keep startup failures visible,
        // without introducing a persistent log.
        let text = crate::platform::wide(&format!(
            "SideStage could not complete the request.\n\n{error}"
        ));
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                windows_sys::core::w!("SideStage"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_and_demo_launches_do_not_attach_a_terminal() {
        assert_eq!(Mode::from_argument(None), Mode::Interactive);
        assert_eq!(Mode::from_argument(Some("--demo")), Mode::Interactive);
        assert_eq!(
            Mode::from_argument(Some("--apply-update")),
            Mode::Interactive
        );
    }
    #[test]
    fn recovery_workers_never_attach_or_show_interactive_errors() {
        for argument in [
            "--guard",
            "--test-worker",
            "--startup",
            "--register-startup",
        ] {
            assert_eq!(Mode::from_argument(Some(argument)), Mode::Background);
        }
    }
    #[test]
    fn explicit_commands_keep_the_terminal_output_path() {
        for argument in [
            "--help",
            "--recover",
            "--smoke-test",
            "--idle-benchmark",
            "--live-benchmark",
            "--unknown",
        ] {
            assert_eq!(Mode::from_argument(Some(argument)), Mode::Command);
        }
    }
}
