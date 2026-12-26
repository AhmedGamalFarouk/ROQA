//! Windows' hidden-icons arrow, pressed through UI Automation on a short worker. Enter would press whatever the
//! taskbar happens to focus: with no arrow that is another corner button, such as the touch keyboard.
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
                TreeScope_Descendants, UIA_InvokePatternId,
            },
            WindowsAndMessaging::{FindWindowExW, FindWindowW, WM_APP},
        },
    },
    core::{Result, w},
};

const FAILED: u32 = WM_APP + 90;
static MISSING: AtomicBool = AtomicBool::new(false);

/// The arrow's picture, the same in every language: a chevron up, or down on a taskbar moved to the top.
fn is_arrow(name: &str) -> bool {
    matches!(
        name,
        "\u{E70D}" | "\u{E70E}" | "\u{E96D}" | "\u{E96E}" | "\u{E971}" | "\u{E972}"
    )
}

/// The arrow among the taskbar's corner buttons; `None` when Windows shows none (no icon is hidden).
fn find() -> Result<Option<IUIAutomationElement>> {
    // SAFETY: UI Automation reads of the shell's taskbar; every returned object is released on drop.
    unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let bar = FindWindowW(w!("Shell_TrayWnd"), None)?;
        // The XAML host: the taskbar's own element lists nothing while it is hidden.
        let xaml = FindWindowExW(
            Some(bar),
            None,
            w!("Windows.UI.Composition.DesktopWindowContentBridge"),
            None,
        )?;
        let all = ui
            .ElementFromHandle(xaml)?
            .FindAll(TreeScope_Descendants, &ui.CreateTrueCondition()?)?;
        let raw = ui.RawViewWalker()?;
        for index in 0..all.Length()? {
            let button = all.GetElement(index)?;
            if button.CurrentClassName()? != "SystemTray.NormalButton" {
                continue;
            }
            let mut part = raw.GetFirstChildElement(&button).ok();
            while let Some(child) = part {
                if is_arrow(&child.CurrentName()?.to_string()) {
                    return Ok(Some(button));
                }
                part = raw.GetNextSiblingElement(&child).ok();
            }
        }
        Ok(None)
    }
}

fn invoke() -> Result<bool> {
    let Some(arrow) = find()? else {
        return Ok(false);
    };
    // SAFETY: the pattern of the element just found.
    unsafe {
        arrow
            .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
            .Invoke()?;
    }
    Ok(true)
}

/// Presses the arrow off the UI thread; `failed` says so when there was none to press.
pub(super) fn press() {
    // SAFETY: a scalar thread-id query on the host.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    let fail = move || {
        MISSING.store(true, Ordering::Release);
        let _ = crate::native_window::post_wake(host, FAILED);
    };
    let spawned = std::thread::Builder::new()
        .name("roqa-tray-arrow".into())
        .spawn(move || {
            // SAFETY: a fresh worker; balanced below on this thread.
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            match invoke() {
                Ok(true) => {}
                Ok(false) => fail(),
                Err(error) => {
                    eprintln!("Hidden icons: {error}");
                    fail();
                }
            }
            if com {
                // SAFETY: balances this worker's successful initialization.
                unsafe { CoUninitialize() };
            }
        });
    if let Err(error) = spawned {
        eprintln!("Hidden icons worker: {error}");
    }
}

/// True once after a press that found nothing to press.
pub(super) fn failed() -> bool {
    MISSING.swap(false, Ordering::AcqRel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_chevron_marks_the_arrow() {
        assert!(is_arrow("\u{E971}") && is_arrow("\u{E70E}"));
        assert!(!is_arrow("ENG") && !is_arrow("\u{E765}") && !is_arrow(""));
    }

    /// Reads this PC's taskbar and presses nothing: run it on a PC with hidden icons.
    #[test]
    #[ignore = "needs a Windows 11 taskbar with hidden icons"]
    fn finds_the_arrow_on_this_pc() {
        // SAFETY: balanced below on this thread.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        assert!(find().expect("the taskbar reads").is_some());
        if com {
            // SAFETY: balances the call above.
            unsafe { CoUninitialize() };
        }
    }
}
