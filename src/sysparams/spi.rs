//! `SystemParametersInfoW`: the GET and SET calls and their error.

/// A failed system call: the `GetLastError` code (87 for a value of the
/// wrong shape).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiError {
    pub code: u32,
}

/// `ERROR_INVALID_PARAMETER`, given for a value of the wrong shape.
pub(crate) const WRONG_SHAPE: ApiError = ApiError { code: 87 };

/// The parameters of one `SystemParametersInfoW` SET.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetCall {
    Ui {
        action: u32,
        ui: u32,
    },
    PvValue {
        action: u32,
        pv: usize,
    },
    PvArray {
        action: u32,
        array: [i32; 3],
    },
    /// `SPI_SETANIMATION`: a pointer to `ANIMATIONINFO { 8, on }`.
    Animation {
        action: u32,
        on: bool,
    },
}

/// `SPI_GETANIMATION`: whether minimize/maximize animation is on (any
/// non-zero `iMinAnimate`).
pub(crate) fn spi_get_animation() -> Result<bool, ApiError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, ANIMATIONINFO, SPI_GETANIMATION,
    };
    let size = std::mem::size_of::<ANIMATIONINFO>() as u32;
    let mut info = ANIMATIONINFO {
        cbSize: size,
        iMinAnimate: 0,
    };
    // SAFETY: `info` is a live ANIMATIONINFO with `cbSize` set, and uiParam
    // is its size, as SPI_GETANIMATION requires.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETANIMATION,
            size,
            (&mut info as *mut ANIMATIONINFO).cast(),
            0,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(info.iMinAnimate != 0)
    }
}

pub(crate) fn last_error() -> ApiError {
    // SAFETY: GetLastError only reads the calling thread's last-error value.
    let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
    ApiError { code }
}

/// `SystemParametersInfoW(action, 0, out, 0)`: a GET into `*out`.
pub(crate) fn spi_get<T>(action: u32, out: &mut T) -> Result<(), ApiError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    // SAFETY: `out` is a live, writable `T` that the caller sized to the
    // action's documented output (u32, BOOL or int[3]); fWinIni 0 writes
    // nothing to the profile.
    let ok = unsafe { SystemParametersInfoW(action, 0, (out as *mut T).cast(), 0) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

/// The `fWinIni` flags of every SET.
const SET_FLAGS: u32 = {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPIF_SENDCHANGE, SPIF_UPDATEINIFILE};
    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
};

/// A structure `SystemParametersInfoW` takes by pointer with its size in
/// `uiParam`.
///
/// # Safety
///
/// The type is `#[repr(C)]` and starts with a `u32` `cbSize`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "first used by accessibility_keys (Task 3)")
)]
pub(crate) unsafe trait SpiStruct {
    /// Sets `cbSize` to the size of the structure.
    fn set_cb_size(&mut self);
}

macro_rules! impl_spi_struct {
    ($($t:ty),+) => {$(
        // SAFETY: a `#[repr(C)]` windows-sys structure whose first field
        // is the `u32` `cbSize`.
        unsafe impl SpiStruct for $t {
            fn set_cb_size(&mut self) {
                self.cbSize = std::mem::size_of::<Self>() as u32;
            }
        }
    )+};
}

impl_spi_struct!(
    windows_sys::Win32::UI::Accessibility::STICKYKEYS,
    windows_sys::Win32::UI::Accessibility::FILTERKEYS,
    windows_sys::Win32::UI::Accessibility::TOGGLEKEYS,
    windows_sys::Win32::UI::Accessibility::MOUSEKEYS
);

/// A GET into a structure that carries its own size (`cbSize` and
/// `uiParam`).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "first used by accessibility_keys (Task 3)")
)]
pub(crate) fn spi_get_sized<T: SpiStruct>(action: u32, value: &mut T) -> Result<(), ApiError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    value.set_cb_size();
    // SAFETY: `value` is a live, writable `T` whose `cbSize` was just set
    // (SpiStruct contract) and uiParam is its size, as the action requires;
    // fWinIni 0 writes nothing to the profile.
    let ok = unsafe {
        SystemParametersInfoW(
            action,
            std::mem::size_of::<T>() as u32,
            (value as *mut T).cast(),
            0,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

/// A SET of a structure that carries its own size, always
/// `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`.
#[expect(dead_code, reason = "first used by accessibility_keys (Task 3)")]
pub(crate) fn spi_set_sized<T: SpiStruct>(action: u32, value: &mut T) -> Result<(), ApiError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    value.set_cb_size();
    // SAFETY: `value` is a live `T` whose `cbSize` was just set (SpiStruct
    // contract) and uiParam is its size, as the action requires; it
    // outlives the call.
    let ok = unsafe {
        SystemParametersInfoW(
            action,
            std::mem::size_of::<T>() as u32,
            (value as *mut T).cast(),
            SET_FLAGS,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

/// One SET, always `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`.
pub(crate) fn spi_set(call: SetCall) -> Result<(), ApiError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    let flags = SET_FLAGS;
    let ok = match call {
        // SAFETY: this action takes its value in uiParam and ignores
        // pvParam, so a null pointer is never dereferenced.
        SetCall::Ui { action, ui } => unsafe {
            SystemParametersInfoW(action, ui, std::ptr::null_mut(), flags)
        },
        // SAFETY: this action takes its value in pvParam itself (cast to
        // a pointer, spec 5.1 "pv"); the system never dereferences it.
        SetCall::PvValue { action, pv } => unsafe {
            SystemParametersInfoW(action, 0, pv as *mut core::ffi::c_void, flags)
        },
        SetCall::PvArray { action, mut array } => {
            // SAFETY: pvParam points to a live int[3] on this stack frame,
            // the layout SPI_SETMOUSE reads; it outlives the call.
            unsafe { SystemParametersInfoW(action, 0, array.as_mut_ptr().cast(), flags) }
        }
        SetCall::Animation { action, on } => {
            use windows_sys::Win32::UI::WindowsAndMessaging::ANIMATIONINFO;
            let size = std::mem::size_of::<ANIMATIONINFO>() as u32;
            let mut info = ANIMATIONINFO {
                cbSize: size,
                iMinAnimate: i32::from(on),
            };
            // SAFETY: pvParam points to a live ANIMATIONINFO with `cbSize`
            // set and uiParam is its size, as SPI_SETANIMATION requires; it
            // outlives the call.
            unsafe {
                SystemParametersInfoW(
                    action,
                    size,
                    (&mut info as *mut ANIMATIONINFO).cast(),
                    flags,
                )
            }
        }
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Accessibility::{FILTERKEYS, MOUSEKEYS, STICKYKEYS, TOGGLEKEYS};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETFILTERKEYS, SPI_GETMOUSEKEYS, SPI_GETSTICKYKEYS, SPI_GETTOGGLEKEYS,
    };

    #[test]
    fn accessibility_structs_have_their_documented_sizes() {
        assert_eq!(std::mem::size_of::<STICKYKEYS>(), 8);
        assert_eq!(std::mem::size_of::<FILTERKEYS>(), 24);
        assert_eq!(std::mem::size_of::<TOGGLEKEYS>(), 8);
        assert_eq!(std::mem::size_of::<MOUSEKEYS>(), 28);
    }

    #[test]
    fn set_cb_size_writes_the_size() {
        // SAFETY: all-zero is a valid value for these plain integer structs.
        let mut s: STICKYKEYS = unsafe { std::mem::zeroed() };
        s.set_cb_size();
        assert_eq!(s.cbSize as usize, std::mem::size_of::<STICKYKEYS>());
        // SAFETY: as above.
        let mut f: FILTERKEYS = unsafe { std::mem::zeroed() };
        f.set_cb_size();
        assert_eq!(f.cbSize as usize, std::mem::size_of::<FILTERKEYS>());
        // SAFETY: as above.
        let mut t: TOGGLEKEYS = unsafe { std::mem::zeroed() };
        t.set_cb_size();
        assert_eq!(t.cbSize as usize, std::mem::size_of::<TOGGLEKEYS>());
        // SAFETY: as above.
        let mut m: MOUSEKEYS = unsafe { std::mem::zeroed() };
        m.set_cb_size();
        assert_eq!(m.cbSize as usize, std::mem::size_of::<MOUSEKEYS>());
    }

    #[test]
    fn every_real_sized_get_returns_its_size() {
        // `spi_get_sized` writes `cbSize` itself, so the `cbSize` assertions
        // prove little; the `Ok(())` (Windows accepted `uiParam` = size) is
        // the check that matters. Read only: never a SET.
        // SAFETY (all four): all-zero is a valid value for these structs.
        let mut s: STICKYKEYS = unsafe { std::mem::zeroed() };
        assert_eq!(spi_get_sized(SPI_GETSTICKYKEYS, &mut s), Ok(()));
        assert_eq!(s.cbSize as usize, std::mem::size_of::<STICKYKEYS>());
        let mut f: FILTERKEYS = unsafe { std::mem::zeroed() };
        assert_eq!(spi_get_sized(SPI_GETFILTERKEYS, &mut f), Ok(()));
        assert_eq!(f.cbSize as usize, std::mem::size_of::<FILTERKEYS>());
        let mut t: TOGGLEKEYS = unsafe { std::mem::zeroed() };
        assert_eq!(spi_get_sized(SPI_GETTOGGLEKEYS, &mut t), Ok(()));
        assert_eq!(t.cbSize as usize, std::mem::size_of::<TOGGLEKEYS>());
        let mut m: MOUSEKEYS = unsafe { std::mem::zeroed() };
        assert_eq!(spi_get_sized(SPI_GETMOUSEKEYS, &mut m), Ok(()));
        assert_eq!(m.cbSize as usize, std::mem::size_of::<MOUSEKEYS>());
    }

    #[test]
    fn animation_info_is_eight_bytes() {
        assert_eq!(
            std::mem::size_of::<windows_sys::Win32::UI::WindowsAndMessaging::ANIMATIONINFO>(),
            8
        );
    }
}
