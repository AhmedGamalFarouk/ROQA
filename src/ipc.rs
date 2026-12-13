use std::{mem::size_of, ptr};
use windows::Win32::{
    Foundation::{
        CloseHandle, E_ACCESSDENIED, E_INVALIDARG, ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER,
        GetLastError, HANDLE, HLOCAL, LocalFree,
    },
    Security::{
        Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    },
    System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentProcess, OpenEventW,
        OpenProcessToken, SetEvent,
    },
    UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId},
};
use windows::core::{Error, HRESULT, PCWSTR, PWSTR, Result};

pub struct OwnedHandle(pub HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: every OwnedHandle contains one valid owned kernel handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Quit,
    ShowNotch,
    HideNotch,
    ShowDock,
    HideDock,
    ShowSettings,
    /// A plain second launch: Settings with the taskbar's way back in its footer.
    Reopen,
    /// A coding agent's report: `roqa.exe agent <name> <state>` (see `agent.rs`).
    Agent,
}
impl Command {
    pub const ALL: [Self; 8] = [
        Self::Quit,
        Self::ShowNotch,
        Self::HideNotch,
        Self::ShowDock,
        Self::HideDock,
        Self::ShowSettings,
        Self::Reopen,
        Self::Agent,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Quit => "quit",
            Self::ShowNotch => "show-notch",
            Self::HideNotch => "hide-notch",
            Self::ShowDock => "show-dock",
            Self::HideDock => "hide-dock",
            Self::ShowSettings => "show-settings",
            Self::Reopen => "reopen",
            Self::Agent => "agent",
        }
    }
    pub fn parse(argument: &str) -> Result<Self> {
        Self::ALL.into_iter().find(|command| argument == format!("--{}", command.name()))
            .ok_or_else(|| Error::new(E_INVALIDARG, "Unknown command. Use --quit, --show-notch, --hide-notch, --show-dock, --hide-dock or --show-settings."))
    }
    pub fn signal(self) -> Result<()> {
        self.signal_after(|| {})
    }
    /// Signals the resident process; `before` runs only once its event opened (ROQA is running), ahead of the signal.
    pub fn signal_after(self, before: impl FnOnce()) -> Result<()> {
        let name = object_name(self.name())?;
        // SAFETY: the name is NUL-terminated; OpenEvent requests only signaling rights.
        unsafe {
            let event = OwnedHandle(OpenEventW(
                EVENT_MODIFY_STATE,
                false,
                PCWSTR(name.as_ptr()),
            )?);
            if matches!(self, Self::ShowSettings | Self::Reopen) {
                grant_foreground_to_resident();
            }
            before();
            SetEvent(event.0)
        }
    }
}

/// The events a permission question is answered on, made by the hook before it asks and named for its process:
/// ROQA sets `allow` or `deny` when the click comes, or `pass` when it cannot show the question. Returned in that order.
pub fn answer_events(id: u32) -> Result<[OwnedHandle; 3]> {
    let make = |word: &str| -> Result<OwnedHandle> {
        let name = object_name(&format!("ask.{id}.{word}"))?;
        // SAFETY: valid terminated name; auto-reset event, no inheritance, default user DACL.
        unsafe {
            Ok(OwnedHandle(CreateEventW(
                None,
                false,
                false,
                PCWSTR(name.as_ptr()),
            )?))
        }
    };
    Ok([make("allow")?, make("deny")?, make("pass")?])
}

/// ROQA's side of the click: sets the answer event of hook process `id`; false if it already gave up.
pub fn answer(id: u32, allow: bool) -> bool {
    signal_answer(id, if allow { "allow" } else { "deny" })
}

/// ROQA cannot show the question of hook process `id`: it asks in the terminal at once instead of after its wait.
pub fn pass(id: u32) -> bool {
    signal_answer(id, "pass")
}

fn signal_answer(id: u32, word: &str) -> bool {
    let Ok(name) = object_name(&format!("ask.{id}.{word}")) else {
        return false;
    };
    // SAFETY: the name is NUL-terminated; OpenEvent requests only signaling rights.
    unsafe {
        OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())).is_ok_and(|event| {
            let event = OwnedHandle(event);
            SetEvent(event.0).is_ok()
        })
    }
}

/// An explicit settings request comes from whatever app the user is in, so this client usually holds the
/// foreground right; pass it to the resident ROQA process only. Without the right Windows refuses,
/// and Settings reports the refusal instead of forcing focus.
fn grant_foreground_to_resident() {
    // SAFETY: scalar lookups of this session's ROQA surface; no messages or foreign memory.
    unsafe {
        let Ok(surface) = FindWindowW(crate::native_window::CLASS, None) else {
            return;
        };
        let mut process = 0;
        GetWindowThreadProcessId(surface, Some(&mut process));
        if process != 0 {
            let _ = AllowSetForegroundWindow(process);
        }
    }
}

pub struct Controls {
    pub events: Vec<OwnedHandle>,
    _instance: OwnedHandle,
}
impl Controls {
    pub fn create() -> Result<Self> {
        let name = object_name("instance")?;
        // SAFETY: default token DACL restricts access; Local namespace scopes the session.
        let created = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) };
        // An instance at another integrity level denies access to its mutex: still "already running".
        if created.as_ref().is_err_and(|e| e.code() == E_ACCESSDENIED) {
            return Err(Error::new(
                HRESULT(crate::error_log::ALREADY_RUNNING),
                "ROQA is already running in this user session.",
            ));
        }
        let instance = OwnedHandle(created?);
        // SAFETY: checked immediately after CreateMutexW, before any unrelated Win32 call.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Err(Error::new(
                HRESULT(crate::error_log::ALREADY_RUNNING),
                "ROQA is already running in this user session.",
            ));
        }
        let events = Command::ALL
            .into_iter()
            .map(create_event)
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            events,
            _instance: instance,
        })
    }
    pub fn handles(&self) -> Vec<HANDLE> {
        self.events.iter().map(|event| event.0).collect()
    }
}

fn create_event(command: Command) -> Result<OwnedHandle> {
    let name = object_name(command.name())?;
    // SAFETY: valid terminated name; auto-reset event, no inheritance, default user DACL.
    unsafe {
        Ok(OwnedHandle(CreateEventW(
            None,
            false,
            false,
            PCWSTR(name.as_ptr()),
        )?))
    }
}

fn object_name(action: &str) -> Result<Vec<u16>> {
    Ok(format!("Local\\ROQA.{}.{}", user_sid()?, action)
        .encode_utf16()
        .chain(Some(0))
        .collect())
}

fn user_sid() -> Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: token output and current-process pseudo-handle are valid.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
    }
    let token = OwnedHandle(token);
    let bytes = token_user(&token)?;
    // SAFETY: token_user returns aligned storage containing a complete TOKEN_USER.
    unsafe { sid_text((bytes.as_ptr() as *const TOKEN_USER).read().User.Sid) }
}

fn token_user(token: &OwnedHandle) -> Result<Vec<usize>> {
    let mut required = 0;
    // SAFETY: first call queries size; second writes only within aligned owned storage.
    unsafe {
        let query = GetTokenInformation(token.0, TokenUser, None, 0, &mut required);
        if query.as_ref().err().map(Error::code) != Some(ERROR_INSUFFICIENT_BUFFER.to_hresult()) {
            return Err(query.err().unwrap_or_else(Error::from_thread));
        }
        let mut bytes = vec![0usize; (required as usize).div_ceil(size_of::<usize>())];
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(bytes.as_mut_ptr().cast()),
            required,
            &mut required,
        )?;
        Ok(bytes)
    }
}

unsafe fn sid_text(sid: windows::Win32::Security::PSID) -> Result<String> {
    let mut text = PWSTR(ptr::null_mut());
    // SAFETY: SID belongs to the still-live token buffer; conversion allocates with LocalAlloc.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)?;
    }
    // SAFETY: the API returned a terminated UTF-16 string that stays live until LocalFree.
    let converted =
        unsafe { text.to_string() }.map_err(|_| Error::new(E_INVALIDARG, "Invalid SID text."));
    // SAFETY: matches the allocation contract of ConvertSidToStringSidW.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
    }
    converted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_parsing_and_names() {
        assert_eq!(Command::parse("--quit").unwrap(), Command::Quit);
        assert_eq!(Command::parse("--show-notch").unwrap(), Command::ShowNotch);
        assert_eq!(Command::parse("--hide-notch").unwrap(), Command::HideNotch);
        assert_eq!(Command::parse("--show-dock").unwrap(), Command::ShowDock);
        assert_eq!(Command::parse("--hide-dock").unwrap(), Command::HideDock);
        assert_eq!(
            Command::parse("--show-settings").unwrap(),
            Command::ShowSettings
        );

        assert_eq!(Command::parse("--agent").unwrap(), Command::Agent);

        assert!(Command::parse("quit").is_err());
        assert!(Command::parse("--unknown").is_err());
        assert!(Command::parse("").is_err());
    }

    #[test]
    fn command_all_includes_quit_first() {
        assert_eq!(Command::ALL[0], Command::Quit);
        assert_eq!(Command::Quit.name(), "quit");
    }

    #[test]
    fn object_name_format() {
        let name_u16 = object_name("quit").unwrap();
        let name = String::from_utf16(&name_u16[..name_u16.len() - 1]).unwrap();
        assert!(name.starts_with("Local\\ROQA."));
        assert!(name.ends_with(".quit"));
    }
}
