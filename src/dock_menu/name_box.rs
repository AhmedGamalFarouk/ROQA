//! The menu's name box: an edit takes the typing, and its row draws what it holds.
use super::*;
use windows::Win32::{
    Foundation::{COLORREF, HANDLE, WPARAM},
    Graphics::Gdi::CreateSolidBrush,
    UI::{
        Controls::{EM_GETSEL, EM_SETLIMITTEXT, EM_SETSEL},
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::{
            CreateWindowExW, ES_AUTOHSCROLL, GetWindowTextW, SendMessageW, SetPropW, WINDOW_STYLE,
            WM_SETFONT, WS_CHILD, WS_VISIBLE,
        },
    },
};
use windows::core::{HSTRING, w};

/// `text` with a caret before its UTF-16 unit `at`.
fn with_caret(text: &str, at: usize) -> String {
    let mut units = 0;
    let byte = text.char_indices().find_map(|(byte, c)| {
        let here = units >= at;
        units += c.len_utf16();
        here.then_some(byte)
    });
    let (before, after) = text.split_at(byte.unwrap_or(text.len()));
    format!("{before}|{after}")
}

impl Menu {
    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.relist(vec![Item::Label, Item::SaveName], Vec::new(), Vec::new())?;
        let (_, panel) = list_layout(self.dpi, 2);
        let row = row_rect(self.dpi, panel, 0);
        let text = HSTRING::from(name);
        self.edit_font = Some(PickerFont::create(self.dpi, 1.0)?);
        // SAFETY: the edit is a standard child of this live owned window; Windows copies its title.
        unsafe {
            let rgb = |color: (u8, u8, u8)| {
                u32::from(color.0) | (u32::from(color.1) << 8) | (u32::from(color.2) << 16)
            };
            let background = rgb((
                self.palette.body.0,
                self.palette.body.1,
                self.palette.body.2,
            ));
            let brush = CreateSolidBrush(COLORREF(background));
            self.edit_brush = Some(brush);
            SetPropW(self.window.0, w!("ROQA.EditBrush"), Some(HANDLE(brush.0)))?;
            SetPropW(
                self.window.0,
                w!("ROQA.EditInk"),
                Some(HANDLE(rgb(self.palette.ink) as usize as *mut _)),
            )?;
            SetPropW(
                self.window.0,
                w!("ROQA.EditFill"),
                Some(HANDLE(background as usize as *mut _)),
            )?;
            let edit = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                &text,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                row.x + dock::px(10, self.dpi),
                row.y + dock::px(6, self.dpi),
                row.width - dock::px(20, self.dpi),
                row.height - dock::px(10, self.dpi),
                Some(self.window.0),
                None,
                None,
                None,
            )?;
            if let Some(font) = &self.edit_font {
                SendMessageW(
                    edit,
                    WM_SETFONT,
                    Some(WPARAM(font.handle.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(40)), Some(LPARAM(0)));
            // The caret goes after the name (an end past the text means its end).
            let end = text.len();
            SendMessageW(
                edit,
                EM_SETSEL,
                Some(WPARAM(end)),
                Some(LPARAM(end as isize)),
            );
            let _ = SetFocus(Some(edit));
            self.edit = Some(edit);
        }
        Ok(())
    }
    pub fn edited_name(&self) -> String {
        let mut text = [0u16; 81];
        let length = self.edit.map_or(0, |edit| {
            // SAFETY: this owned child outlives the call and the output buffer is bounded.
            unsafe { GetWindowTextW(edit, &mut text) }
        }) as usize;
        String::from_utf16_lossy(&text[..length])
    }

    /// The name box as its row shows it, caret included: the composed surface covers the edit itself.
    pub(super) fn typed_name(&self) -> Option<String> {
        let edit = self.edit?;
        let mut caret = 0u32;
        // SAFETY: this owned child outlives the call, which writes the caret's place in UTF-16 units.
        unsafe {
            let end = Some(LPARAM(&raw mut caret as isize));
            SendMessageW(edit, EM_GETSEL, None, end);
        }
        Some(with_caret(&self.edited_name(), caret as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_box_shows_its_caret_between_whole_characters() {
        for (text, at, shown) in [
            ("", 0, "|"),
            ("Work", 0, "|Work"),
            ("Work", 2, "Wo|rk"),
            ("Work", 9, "Work|"),
            ("\u{1F319} b", 2, "\u{1F319}| b"),
        ] {
            assert_eq!(with_caret(text, at), shown);
        }
    }
}
