//! What wkhtmltopdf takes from Windows: its fonts, and the user's formats of
//! dates and times. Everywhere else nothing here has any effect.

/// Pick and measure fonts as wkhtmltopdf does on Windows, or with `compat`
/// off only make up for what DirectWrite does not find.
pub fn use_fonts(compat: bool) {
    #[cfg(windows)]
    {
        let _ = shodo::windows::FONTS.set(fonts(compat, unsafe { windows_sys::Win32::Globalization::GetACP() }));
        fulgur_raikiri::WK_GDI_BOLD.store(compat, std::sync::atomic::Ordering::Relaxed);
    }
    #[cfg(not(windows))]
    let _ = compat;
}

/// The fonts for a system whose language uses the code page `acp`.
#[cfg(any(windows, test))]
fn fonts(compat: bool, acp: u32) -> shodo::windows::Fonts {
    // The fonts Qt 4 tries for missing characters (its `tryFonts`), after
    // the standard font of WebKit.
    let tried = match acp {
        932 => ["MS UI Gothic", "Arial", "Gulim", "SimSun", "PMingLiU"],
        936 => ["SimSun", "Arial", "PMingLiU", "Gulim", "MS UI Gothic"],
        949 => ["Gulim", "Arial", "PMingLiU", "SimSun", "MS UI Gothic"],
        950 => ["PMingLiU", "Arial", "SimSun", "Gulim", "MS UI Gothic"],
        _ => ["Arial", "MS UI Gothic", "Gulim", "SimSun", "PMingLiU"],
    };
    let mut last = vec!["Yu Gothic UI", "Meiryo", "Microsoft YaHei UI", "Microsoft JhengHei UI", "Malgun Gothic"];
    match acp {
        936 => last.swap(0, 2),
        949 => last.swap(0, 4),
        950 => last.swap(0, 3),
        _ => {}
    }
    last.extend(["MS UI Gothic", "SimSun", "Segoe UI", "Segoe UI Symbol", "Segoe UI Emoji", "Cambria Math", "SimSun-ExtB"]);
    shodo::windows::Fonts {
        first: if compat { ["Times New Roman"].into_iter().chain(tried).collect() } else { vec!["Arial"] },
        last,
        monospace: compat.then_some("Courier New"),
        whole_advances: compat,
    }
}

/// Today in the user's short format (`2026/12/23`).
pub fn date() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx};
        use std::ptr::null;
        text(|buffer, len| unsafe { GetDateFormatEx(null(), DATE_SHORTDATE, null(), null(), buffer, len, null()) })
    }
    #[cfg(not(windows))]
    None
}

/// The time in the user's format (`9:05:00`).
pub fn time() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::GetTimeFormatEx;
        use std::ptr::null;
        text(|buffer, len| unsafe { GetTimeFormatEx(null(), 0, null(), null(), buffer, len) })
    }
    #[cfg(not(windows))]
    None
}

/// The text that `write` puts in a buffer, whose length it returns with the
/// zero at its end.
#[cfg(windows)]
fn text(write: impl Fn(*mut u16, i32) -> i32) -> Option<String> {
    let mut buffer = [0_u16; 128];
    let len = usize::try_from(write(buffer.as_mut_ptr(), buffer.len() as i32)).ok()?;
    String::from_utf16(buffer.get(..len.checked_sub(1)?)?).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn fonts_of_the_system_language_come_first() {
        let first = |acp| super::fonts(true, acp).first[1];
        assert_eq!((first(932), first(936), first(1252)), ("MS UI Gothic", "SimSun", "Arial"));
        let last = |acp| super::fonts(false, acp).last[0];
        assert_eq!((last(932), last(936), last(949)), ("Yu Gothic UI", "Microsoft YaHei UI", "Malgun Gothic"));
    }
}
