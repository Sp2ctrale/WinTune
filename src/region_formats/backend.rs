//! The region backend: the NLS functions behind the `RegionApi` trait, and a
//! fake for tests (spec 5.4).

use super::{RegionId, RF_DESCRIPTORS};
pub use crate::sysparams::ApiError;
use crate::sysparams::{last_error, SETTINGCHANGE_TIMEOUT_MS};
use windows_sys::Win32::Foundation::{ERROR_INVALID_DATA, SYSTEMTIME};
use windows_sys::Win32::Globalization::{
    GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, GetUserDefaultLocaleName, SetLocaleInfoW,
    LOCALE_NOUSEROVERRIDE, LOCALE_SLOCALIZEDDISPLAYNAME, LOCALE_USER_DEFAULT,
};

pub trait RegionApi: Send + Sync {
    fn get(&self, id: RegionId) -> Result<String, ApiError>;
    /// The locale's own value, ignoring the user's overrides.
    fn get_default(&self, id: RegionId) -> Result<String, ApiError>;
    fn set(&self, id: RegionId, value: &str) -> Result<(), ApiError>;
    fn locale_name(&self) -> Result<String, ApiError>;
    fn display_name(&self) -> Result<String, ApiError>;
    fn format_date(&self, picture: &str) -> Result<String, ApiError>;
    fn format_time(&self, picture: &str) -> Result<String, ApiError>;
}

/// The instant every sample is formatted at: Monday 9 March 2026, 14:05:09.
pub(crate) const SAMPLE_INSTANT: SYSTEMTIME = SYSTEMTIME {
    wYear: 2026,
    wMonth: 3,
    wDayOfWeek: 1,
    wDay: 9,
    wHour: 14,
    wMinute: 5,
    wSecond: 9,
    wMilliseconds: 0,
};

/// `LOCALE_NAME_MAX_LENGTH`, in UTF-16 units with the NUL.
pub(crate) const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// The text up to the first NUL; a lone surrogate is `ERROR_INVALID_DATA`.
pub(crate) fn decode(units: &[u16]) -> Result<String, ApiError> {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16(&units[..end]).map_err(|_| ApiError {
        code: ERROR_INVALID_DATA,
    })
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Runs `call(buffer, len)` twice, first with len 0 for the size, and
/// decodes the filled buffer. `call` returns the count written (0 = failed).
fn sized(mut call: impl FnMut(*mut u16, i32) -> i32) -> Result<String, ApiError> {
    let size = call(std::ptr::null_mut(), 0);
    if size <= 0 {
        return Err(last_error());
    }
    let mut buf = vec![0u16; size as usize];
    let written = call(buf.as_mut_ptr(), size);
    if written <= 0 {
        return Err(last_error());
    }
    decode(&buf[..written as usize])
}

fn lctype(id: RegionId) -> u32 {
    RF_DESCRIPTORS
        .iter()
        .find(|d| d.id == id)
        .expect("every region id has a descriptor")
        .lctype
}

fn locale_info(lctype: u32) -> Result<String, ApiError> {
    sized(|buf, len| {
        // SAFETY: a NULL locale name means the user default; `buf` is null
        // with len 0 (size query) or points to `len` writable u16 units.
        unsafe { GetLocaleInfoEx(std::ptr::null(), lctype, buf, len) }
    })
}

/// The real backend: the NLS functions.
pub struct NlsRegion;

impl RegionApi for NlsRegion {
    fn get(&self, id: RegionId) -> Result<String, ApiError> {
        locale_info(lctype(id))
    }

    fn get_default(&self, id: RegionId) -> Result<String, ApiError> {
        locale_info(lctype(id) | LOCALE_NOUSEROVERRIDE)
    }

    fn set(&self, id: RegionId, value: &str) -> Result<(), ApiError> {
        let text = wide(value);
        // SAFETY: `text` is a NUL-terminated UTF-16 string that outlives the
        // call; LOCALE_USER_DEFAULT is the documented user locale constant.
        let ok = unsafe { SetLocaleInfoW(LOCALE_USER_DEFAULT, lctype(id), text.as_ptr()) };
        if ok == 0 {
            Err(last_error())
        } else {
            Ok(())
        }
    }

    fn locale_name(&self) -> Result<String, ApiError> {
        let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
        // SAFETY: `buf` is writable for the LOCALE_NAME_MAX_LENGTH units
        // passed as its size.
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 0 {
            return Err(last_error());
        }
        decode(&buf[..n as usize])
    }

    fn display_name(&self) -> Result<String, ApiError> {
        locale_info(LOCALE_SLOCALIZEDDISPLAYNAME)
    }

    fn format_date(&self, picture: &str) -> Result<String, ApiError> {
        let pic = wide(picture);
        sized(|buf, len| {
            // SAFETY: NULL locale name = user default; `SAMPLE_INSTANT` and
            // `pic` (NUL-terminated) are live; `buf` is null with len 0 or
            // writable for `len` units; the calendar argument may be NULL
            // when a picture is given.
            unsafe {
                GetDateFormatEx(
                    std::ptr::null(),
                    0,
                    &SAMPLE_INSTANT,
                    pic.as_ptr(),
                    buf,
                    len,
                    std::ptr::null(),
                )
            }
        })
    }

    fn format_time(&self, picture: &str) -> Result<String, ApiError> {
        let pic = wide(picture);
        sized(|buf, len| {
            // SAFETY: NULL locale name = user default; `SAMPLE_INSTANT` and
            // `pic` (NUL-terminated) are live; `buf` is null with len 0 or
            // writable for `len` units.
            unsafe { GetTimeFormatEx(std::ptr::null(), 0, &SAMPLE_INSTANT, pic.as_ptr(), buf, len) }
        })
    }
}

/// Tells running programs the international settings changed. The result is
/// ignored: the values are already stored. Never called by tests.
pub fn broadcast_intl() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    let area = wide("intl");
    let mut result = 0usize;
    // SAFETY: `area` is a NUL-terminated UTF-16 string that outlives the
    // call; SMTO_ABORTIFHUNG + timeout keep a hung window from blocking us.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            area.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            SETTINGCHANGE_TIMEOUT_MS,
            &mut result,
        );
    }
}

/// Opens Windows' Region settings page. True when the shell accepted it.
/// Never called by tests.
pub fn open_region_settings() -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide("open");
    let target = wide("ms-settings:regionformatting");
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call;
    // the other pointers are documented as optional (NULL).
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as usize > 32
}

/// A call made to the fake.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RfCall {
    Get(RegionId),
    GetDefault(RegionId),
    Set(RegionId, String),
    LocaleName,
    DisplayName,
    FormatDate(String),
    FormatTime(String),
}

#[cfg(test)]
#[derive(Default)]
struct FakeState {
    values: std::collections::HashMap<RegionId, String>,
    defaults: std::collections::HashMap<RegionId, String>,
    locale: String,
    display: String,
    fail_get: std::collections::HashSet<RegionId>,
    fail_default: std::collections::HashSet<RegionId>,
    fail_set: std::collections::HashSet<RegionId>,
    /// Ids whose GETs fail after a SET of them.
    fail_readback: std::collections::HashSet<RegionId>,
    poisoned: std::collections::HashSet<RegionId>,
    fail_locale: bool,
    fail_display: bool,
    fail_format: std::collections::HashSet<String>,
    keep: std::collections::HashMap<RegionId, String>,
    calls: Vec<RfCall>,
}

/// A map of live values with a call log; can fail any call, keep another
/// value after a SET, and change a value or the locale from outside.
#[cfg(test)]
pub(crate) struct FakeRegion {
    state: std::sync::Mutex<FakeState>,
}

#[cfg(test)]
impl FakeRegion {
    /// Seeded with the fr-FR values observed on the owner's machine (3.6).
    pub(crate) fn new() -> Self {
        use RegionId::*;
        let values: std::collections::HashMap<RegionId, String> = [
            (ShortDate, "dd/MM/yyyy"),
            (LongDate, "dddd d MMMM yyyy"),
            (FirstDayOfWeek, "0"),
            (FirstWeekOfYear, "2"),
            (LongTime, "HH:mm:ss"),
            (ShortTime, "HH:mm"),
            (AmSymbol, ""),
            (PmSymbol, ""),
            (DecimalSymbol, ","),
            (GroupingSymbol, "\u{202F}"),
            (DigitGrouping, "3;0"),
            (DecimalDigits, "2"),
            (LeadingZero, "1"),
            (NegativeNumberFormat, "1"),
            (ListSeparator, ";"),
            (Measurement, "0"),
            (CurrencySymbol, "€"),
            (CurrencyPositiveFormat, "3"),
            (CurrencyNegativeFormat, "8"),
            (CurrencyDecimalDigits, "2"),
            (CurrencyDecimalSymbol, ","),
            (CurrencyGroupingSymbol, "\u{202F}"),
        ]
        .into_iter()
        .map(|(id, v)| (id, v.to_string()))
        .collect();
        FakeRegion {
            state: std::sync::Mutex::new(FakeState {
                defaults: values.clone(),
                values,
                locale: "fr-FR".into(),
                display: "French (France)".into(),
                ..FakeState::default()
            }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().expect("fake region lock")
    }

    /// The stored value, without logging a call.
    pub(crate) fn value(&self, id: RegionId) -> String {
        self.state().values[&id].clone()
    }

    /// A change made elsewhere (not logged).
    pub(crate) fn put(&self, id: RegionId, v: &str) {
        self.state().values.insert(id, v.to_string());
    }

    pub(crate) fn put_default(&self, id: RegionId, v: &str) {
        self.state().defaults.insert(id, v.to_string());
    }

    pub(crate) fn set_locale(&self, name: &str) {
        self.state().locale = name.to_string();
    }

    pub(crate) fn fail_get(&self, id: RegionId) {
        self.state().fail_get.insert(id);
    }

    pub(crate) fn fail_default(&self, id: RegionId) {
        self.state().fail_default.insert(id);
    }

    pub(crate) fn fail_set(&self, id: RegionId) {
        self.state().fail_set.insert(id);
    }

    /// After a SET of `id`, GETs of `id` fail.
    pub(crate) fn fail_readback(&self, id: RegionId) {
        self.state().fail_readback.insert(id);
    }

    pub(crate) fn fail_locale(&self, on: bool) {
        self.state().fail_locale = on;
    }

    pub(crate) fn fail_display(&self) {
        self.state().fail_display = true;
    }

    /// `format_date` and `format_time` fail for this picture.
    pub(crate) fn fail_format(&self, picture: &str) {
        self.state().fail_format.insert(picture.to_string());
    }

    /// Later SETs of `id` succeed but leave `v` as the live value.
    pub(crate) fn keep(&self, id: RegionId, v: &str) {
        self.state().keep.insert(id, v.to_string());
    }

    pub(crate) fn calls(&self) -> Vec<RfCall> {
        self.state().calls.clone()
    }

    pub(crate) fn sets(&self) -> Vec<(RegionId, String)> {
        self.state()
            .calls
            .iter()
            .filter_map(|c| match c {
                RfCall::Set(id, v) => Some((*id, v.clone())),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn format_calls(&self) -> usize {
        self.state()
            .calls
            .iter()
            .filter(|c| matches!(c, RfCall::FormatDate(_) | RfCall::FormatTime(_)))
            .count()
    }
}

#[cfg(test)]
const DENIED: ApiError = ApiError { code: 5 };

#[cfg(test)]
impl RegionApi for FakeRegion {
    fn get(&self, id: RegionId) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::Get(id));
        if s.fail_get.contains(&id) || s.poisoned.contains(&id) {
            return Err(DENIED);
        }
        Ok(s.values[&id].clone())
    }

    fn get_default(&self, id: RegionId) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::GetDefault(id));
        if s.fail_default.contains(&id) {
            return Err(DENIED);
        }
        Ok(s.defaults[&id].clone())
    }

    fn set(&self, id: RegionId, value: &str) -> Result<(), ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::Set(id, value.to_string()));
        if s.fail_set.contains(&id) {
            return Err(DENIED);
        }
        let live = s
            .keep
            .get(&id)
            .cloned()
            .unwrap_or_else(|| value.to_string());
        s.values.insert(id, live);
        if s.fail_readback.contains(&id) {
            s.poisoned.insert(id);
        }
        Ok(())
    }

    fn locale_name(&self) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::LocaleName);
        if s.fail_locale {
            return Err(DENIED);
        }
        Ok(s.locale.clone())
    }

    fn display_name(&self) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::DisplayName);
        if s.fail_display {
            return Err(DENIED);
        }
        Ok(s.display.clone())
    }

    fn format_date(&self, picture: &str) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::FormatDate(picture.to_string()));
        if s.fail_format.contains(picture) {
            return Err(DENIED);
        }
        Ok(format!("date:{picture}"))
    }

    fn format_time(&self, picture: &str) -> Result<String, ApiError> {
        let mut s = self.state();
        s.calls.push(RfCall::FormatTime(picture.to_string()));
        if s.fail_format.contains(picture) {
            return Err(DENIED);
        }
        Ok(format!("time:{picture}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_instant_is_monday_9_march_2026_at_14_05_09() {
        let t = SAMPLE_INSTANT;
        assert_eq!(
            (
                t.wYear,
                t.wMonth,
                t.wDayOfWeek,
                t.wDay,
                t.wHour,
                t.wMinute,
                t.wSecond,
                t.wMilliseconds
            ),
            (2026, 3, 1, 9, 14, 5, 9, 0)
        );
    }

    #[test]
    fn utf16_is_decoded_or_is_invalid_data() {
        assert_eq!(decode(&[0x41, 0]), Ok("A".to_string()));
        assert_eq!(decode(&[0x202F, 0]), Ok("\u{202F}".to_string()));
        assert_eq!(decode(&[0]), Ok(String::new()));
        assert_eq!(decode(&[0xD800, 0]), Err(ApiError { code: 13 }));
    }

    #[test]
    fn the_fake_starts_as_fr_fr_and_logs_every_call() {
        use RegionId::*;
        let f = FakeRegion::new();
        assert_eq!(f.value(GroupingSymbol), "\u{202F}");
        assert_eq!(f.locale_name(), Ok("fr-FR".to_string()));
        assert_eq!(f.format_date("yyyy"), Ok("date:yyyy".to_string()));
        f.keep(ShortDate, "x");
        assert_eq!(f.set(ShortDate, "y"), Ok(()));
        assert_eq!(f.get(ShortDate), Ok("x".to_string()));
        f.fail_readback(LongDate);
        assert_eq!(f.set(LongDate, "d"), Ok(()));
        assert_eq!(f.get(LongDate), Err(ApiError { code: 5 }));
        assert_eq!(
            f.calls(),
            vec![
                RfCall::LocaleName,
                RfCall::FormatDate("yyyy".into()),
                RfCall::Set(ShortDate, "y".into()),
                RfCall::Get(ShortDate),
                RfCall::Set(LongDate, "d".into()),
                RfCall::Get(LongDate),
            ]
        );
        assert_eq!(f.format_calls(), 1);
        assert_eq!(f.sets().len(), 2);
    }

    #[test]
    fn every_real_read_returns_text() {
        // Read-only: never calls `set`.
        let real = NlsRegion;
        for d in RF_DESCRIPTORS.iter() {
            assert!(real.get(d.id).is_ok(), "get {:?}", d.id);
            assert!(real.get_default(d.id).is_ok(), "get_default {:?}", d.id);
        }
        assert!(real.locale_name().unwrap().contains('-'));
        assert!(!real.display_name().unwrap().is_empty());
        assert_eq!(real.format_date("yyyy-MM-dd"), Ok("2026-03-09".to_string()));
        assert_eq!(real.format_time("HH:mm"), Ok("14:05".to_string()));
    }
}
