//! Region formats: the background scan that reads every format, the values
//! picked but not applied yet, the per-row "Custom…" flags, the row rules,
//! the picture previews and the two presets. Apply itself is
//! `jobs::start_rf_apply`, one job with the pending values.

use super::{kit, WinTuneApp};
use crate::i18n::messages;
use crate::region_formats::{
    check_pair, check_value, first_pattern, load_rf_store, scan_region_formats, ApiError,
    PictureKind, RegionId, RegionOriginal, RfBackupStore, RfChange, RfControl, RfRule, RfScan,
    SYMBOL_PAIRS,
};
use crate::tasks::{BackgroundJob, JobPoll};
use eframe::egui;

pub(super) type RfScanJob = BackgroundJob<RfScan>;

/// The page's two header buttons (spec 5.7). They set pending values only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RfPreset {
    /// ISO 8601 dates, 24-hour times, Monday first, ISO weeks.
    Iso,
    /// Every row to its locale default, when that default can be written.
    Defaults,
}

/// The values of the ISO 8601 preset (spec 5.7).
const ISO_VALUES: [(RegionId, &str); 5] = [
    (RegionId::ShortDate, "yyyy-MM-dd"),
    (RegionId::LongTime, "HH:mm:ss"),
    (RegionId::ShortTime, "HH:mm"),
    (RegionId::FirstDayOfWeek, "0"),
    (RegionId::FirstWeekOfYear, "2"),
];

/// The other side of the decimal / grouping pair `id` belongs to.
fn pair_partner(id: RegionId) -> Option<RegionId> {
    SYMBOL_PAIRS.iter().find_map(|&(a, b)| {
        if id == a {
            Some(b)
        } else if id == b {
            Some(a)
        } else {
            None
        }
    })
}

impl WinTuneApp {
    pub(super) fn reload_rf_store(&mut self) {
        match load_rf_store(&self.env.rf_store_path) {
            Ok(store) => {
                self.rf_store = store;
                self.rf_store_error = None;
            }
            Err(e) => {
                self.rf_store = RfBackupStore::default();
                let text = messages::load_error(self.tr, &e);
                self.notify(kit::ToastKind::Error, text);
                self.rf_store_error = Some(e);
            }
        }
    }

    /// Schedules a scan; it starts as soon as no job is running.
    pub(super) fn request_rf_scan(&mut self) {
        self.rf_scan_needed = true;
    }

    /// Called every frame: collects a finished scan and starts a pending one.
    /// The last result stays shown while the next scan runs.
    pub(super) fn pump_rf_scan(&mut self, ctx: &egui::Context) {
        if let Some(job) = self.rf_scan_job.as_mut() {
            match job.poll() {
                JobPoll::Running => return,
                JobPoll::Finished(scan) => self.adopt_rf_scan(scan),
                JobPoll::Panicked(msg) => {
                    let text = self.tr.t_args("rf.scan_failed", &[&msg]);
                    self.notify(kit::ToastKind::Error, text);
                }
            }
            self.rf_scan_job = None;
        }

        // Reading while a job writes would show transient values.
        if !self.rf_scan_needed || self.is_busy() {
            return;
        }
        self.rf_scan_needed = false;

        let env = self.env.clone();
        let repaint_ctx = ctx.clone();
        self.rf_scan_job = Some(BackgroundJob::spawn(
            "Reading the region formats",
            move || repaint_ctx.request_repaint(),
            move |_| scan_region_formats(&*env.region, &*env.input_account),
        ));
    }

    /// A finished scan replaces the last one. The previews are made again
    /// (the day and month names may have changed). A locale name other than
    /// the last one read drops every pending value and closes every
    /// "Custom…" field (ruling R2), with a toast when that dropped something
    /// (controller ruling); a failed locale read neither drops nor replaces
    /// it. Then a value the live one already matches, or for a format
    /// Windows could not read, is no longer pending.
    fn adopt_rf_scan(&mut self, scan: RfScan) {
        self.rf_previews.clear();
        if let Some(new) = scan.locale_name() {
            if self.rf_last_locale.as_deref().is_some_and(|old| old != new) {
                let dropped = !self.rf_pending.is_empty() || !self.rf_custom_open.is_empty();
                self.rf_pending.clear();
                self.rf_custom_open.clear();
                if dropped {
                    let text = self.tr.t("rf.locale_changed");
                    self.notify(kit::ToastKind::Info, text);
                }
            }
            self.rf_last_locale = Some(new.to_string());
        }
        self.rf_pending
            .retain(|&id, wanted| scan.live(id).is_some_and(|live| live != wanted));
        self.rf_scan = Some(scan);
    }

    /// The live value of `id`, `None` before the first scan and for a
    /// format Windows could not read (a locked row).
    fn rf_live(&self, id: RegionId) -> Option<&str> {
        self.rf_scan.as_ref()?.live(id)
    }

    /// The value the page shows: the pending one, else the live one. `None`
    /// before the first scan and for a locked row.
    pub(super) fn rf_display(&self, id: RegionId) -> Option<String> {
        let live = self.rf_live(id)?;
        Some(
            self.rf_pending
                .get(&id)
                .map_or(live, String::as_str)
                .to_string(),
        )
    }

    /// The value this user had before WinTune first changed `id`.
    pub(super) fn rf_original(&self, id: RegionId) -> Option<&RegionOriginal> {
        self.rf_store.original(&self.env.user_label, id.key())
    }

    /// Records a value; one equal to the live value (or for a row the last
    /// scan could not read) is no pending change. A pending picture that is
    /// in none of its dropdown's entries (fixed, live, default) opens the
    /// row's "Custom…" field. The field is never closed here (ruling R1):
    /// typing through a fixed entry or back to the live value keeps it open.
    pub(super) fn set_rf_wanted(&mut self, id: RegionId, v: String) {
        let Some(scan) = self.rf_scan.as_ref() else {
            self.rf_pending.remove(&id);
            return;
        };
        let Some(live) = scan.live(id) else {
            self.rf_pending.remove(&id);
            return;
        };
        if v == live {
            self.rf_pending.remove(&id);
            return;
        }
        let in_no_entry = matches!(id.control(), RfControl::Picture(_))
            && !id.fixed_pictures().contains(&v.as_str())
            && scan.default(id) != Some(v.as_str());
        if in_no_entry {
            self.rf_custom_open.insert(id);
        }
        self.rf_pending.insert(id, v);
    }

    /// Picks a dropdown entry: its value, and the "Custom…" field closes.
    pub(super) fn choose_rf_entry(&mut self, id: RegionId, v: String) {
        self.set_rf_wanted(id, v);
        self.rf_custom_open.remove(&id);
    }

    /// Picks "Custom…": the row's field opens.
    pub(super) fn open_rf_custom(&mut self, id: RegionId) {
        self.rf_custom_open.insert(id);
    }

    pub(super) fn rf_custom_is_open(&self, id: RegionId) -> bool {
        self.rf_custom_open.contains(&id)
    }

    /// The rule the pending value of `id` breaks, `None` when there is no
    /// pending value or it may be written. A decimal / grouping pair is
    /// checked on the resulting values of both sides (pending, else live),
    /// so it marks every pending side (ruling R3); with the partner locked
    /// the page cannot check it (ruling R9).
    pub(super) fn rf_row_rule(&self, id: RegionId) -> Option<RfRule> {
        let pending = self.rf_pending.get(&id)?;
        if let Some(rule) = check_value(id, pending) {
            return Some(rule);
        }
        let partner = pair_partner(id)?;
        let partner_live = self.rf_live(partner)?;
        let theirs = self
            .rf_pending
            .get(&partner)
            .map_or(partner_live, String::as_str);
        check_pair(pending, theirs)
    }

    /// Whether any pending value breaks a rule: Apply is disabled.
    pub(super) fn rf_any_invalid(&self) -> bool {
        self.rf_pending
            .keys()
            .any(|&id| self.rf_row_rule(id).is_some())
    }

    /// The symbol the samples use for `id`: the pending value while it may
    /// be written, else the live one, else nothing.
    pub(super) fn rf_sample_symbol(&self, id: RegionId) -> String {
        self.rf_pending
            .get(&id)
            .filter(|v| check_value(id, v).is_none())
            .map(String::as_str)
            .or_else(|| self.rf_live(id))
            .unwrap_or_default()
            .to_string()
    }

    /// How Windows shows `picture` on the sample instant, asked once per
    /// picture until the next scan (spec 5.2). A time list (a live
    /// `short_time` with `;`) shows its first pattern; a date picture is
    /// never cut (ruling P14).
    pub(super) fn rf_preview(
        &mut self,
        kind: PictureKind,
        picture: &str,
    ) -> Result<String, ApiError> {
        let shown = match kind {
            PictureKind::Date => picture,
            PictureKind::Time => first_pattern(picture),
        };
        let key = (kind, shown.to_string());
        if let Some(cached) = self.rf_previews.get(&key) {
            return cached.clone();
        }
        let result = match kind {
            PictureKind::Date => self.env.region.format_date(shown),
            PictureKind::Time => self.env.region.format_time(shown),
        };
        self.rf_previews.insert(key, result.clone());
        result
    }

    /// Why the "Windows default" choice of `id` is unusable (its hover
    /// text): the default could not be read, it fails the rules (ruling
    /// R4), or it is already the shown value. `None` when it can be picked,
    /// and before the first scan.
    pub(super) fn rf_default_block(&self, id: RegionId) -> Option<String> {
        let scan = self.rf_scan.as_ref()?;
        if let Some(e) = scan.default_error(id) {
            return Some(self.tr.t_args("rf.default_unreadable", &[&e.code]));
        }
        let default = scan.default(id)?;
        if check_value(id, default).is_some() {
            return Some(self.tr.t("rf.default_unusable"));
        }
        if self.rf_display(id).as_deref() == Some(default) {
            return Some(self.tr.t("rf.default_shown"));
        }
        None
    }

    /// "ISO 8601" / "Format defaults": pending values only, through
    /// `set_rf_wanted`; a locked row is never filled. "Format defaults"
    /// skips a readable row whose default could not be read or fails the
    /// rules, and says how many it kept (ruling R10).
    pub(super) fn apply_rf_preset(&mut self, preset: RfPreset) {
        let Some(scan) = self.rf_scan.as_ref() else {
            return;
        };
        let readable: Vec<RegionId> = RegionId::ALL
            .into_iter()
            .filter(|&id| scan.live(id).is_some())
            .collect();
        let wanted: Vec<(RegionId, String)> = match preset {
            RfPreset::Iso => ISO_VALUES
                .iter()
                .filter(|(id, _)| readable.contains(id))
                .map(|&(id, v)| (id, v.to_string()))
                .collect(),
            RfPreset::Defaults => readable
                .iter()
                .filter_map(|&id| {
                    let default = scan.default(id)?;
                    check_value(id, default)
                        .is_none()
                        .then(|| (id, default.to_string()))
                })
                .collect(),
        };
        // Every readable row the defaults preset could not fill.
        let skipped = match preset {
            RfPreset::Iso => 0,
            RfPreset::Defaults => readable.len() - wanted.len(),
        };
        for (id, v) in wanted {
            self.set_rf_wanted(id, v);
        }
        if skipped > 0 {
            let text = if skipped == 1 {
                self.tr.t("rf.preset.skipped_one")
            } else {
                self.tr.t_args("rf.preset.skipped", &[&skipped])
            };
            self.notify(kit::ToastKind::Info, text);
        }
    }

    /// The changes Apply writes, in catalog order: one per pending value of
    /// a row the last scan read and whose live value differs. Empty before
    /// the first scan and while WinTune runs as another account than the
    /// session's.
    pub(super) fn rf_changes(&self) -> Vec<RfChange> {
        let Some(scan) = self.rf_scan.as_ref().filter(|s| s.account_ok()) else {
            return Vec::new();
        };
        self.rf_pending
            .iter()
            .filter(|&(&id, wanted)| scan.live(id).is_some_and(|live| live != wanted))
            .map(|(&id, value)| RfChange {
                id,
                value: value.clone(),
            })
            .collect()
    }

    pub(super) fn rf_pending_count(&self) -> usize {
        self.rf_changes().len()
    }

    /// "Discard": forgets the pending values and closes every "Custom…"
    /// field.
    pub(super) fn discard_rf_changes(&mut self) {
        self.rf_pending.clear();
        self.rf_custom_open.clear();
    }

    /// How the UI names a saved format (as in History's saved originals):
    /// its title, else the raw key of a format this version does not know.
    pub(super) fn rf_slot_name(&self, key: &str) -> String {
        match RegionId::from_key(key) {
            Some(id) => messages::rf_title(self.tr, id),
            None => key.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::region_formats::AccountCheck;
    use crate::region_formats::RegionId::*;
    use egui::RawInput;
    use std::collections::{BTreeMap, BTreeSet};

    fn scanned(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        rescan(&mut app, ctx);
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_rf_scan();
        run_until_rf_scanned(app, ctx);
    }

    fn pending(pairs: &[(RegionId, &str)]) -> BTreeMap<RegionId, String> {
        pairs.iter().map(|&(id, v)| (id, v.to_string())).collect()
    }

    #[test]
    fn the_region_scan_runs_in_background_and_waits_for_jobs() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert!(app.rf_scan.is_none());
        let release = hold_job(&mut app);

        app.request_rf_scan();
        frame(&mut app, &ctx, RawInput::default());
        assert!(app.rf_scan_job.is_none(), "scan started during a job");
        assert!(app.rf_scan_needed);
        assert_eq!(fx.fake_region().calls(), [], "read during a job");

        release.send(()).unwrap();
        run_until_idle(&mut app, &ctx);
        run_until_rf_scanned(&mut app, &ctx);
        let scan = app.rf_scan.as_ref().expect("scanned");
        assert_eq!(scan.values.len(), 22);
        assert!(scan.account_ok());
        assert_eq!(app.rf_last_locale.as_deref(), Some("fr-FR"));
        assert_eq!(fx.fake_region().sets(), [], "a scan never writes");
    }

    #[test]
    fn a_panicking_region_scan_is_a_toast() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.rf_scan_job = Some(BackgroundJob::spawn(
            "Reading the region formats",
            || {},
            |_| -> RfScan { panic!("boom") },
        ));
        run_until_rf_scanned(&mut app, &ctx);
        assert!(
            app.last_notice()
                .starts_with("Could not read the region formats: "),
            "{}",
            app.last_notice()
        );
        assert!(app.rf_scan.is_none());
    }

    #[test]
    fn a_scan_drops_choices_the_live_value_matches_or_cannot_read() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.rf_pending = pending(&[
            (ShortDate, "yyyy-MM-dd"),
            (ListSeparator, ","),
            (CurrencySymbol, "$"),
        ]);
        // Settings made the short date change itself; the list read fails.
        fx.fake_region().put(ShortDate, "yyyy-MM-dd");
        fx.fake_region().fail_get(ListSeparator);

        rescan(&mut app, &ctx);

        assert_eq!(app.rf_pending, pending(&[(CurrencySymbol, "$")]));
    }

    #[test]
    fn a_new_locale_drops_every_choice_and_closes_custom_fields() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.set_rf_wanted(ShortDate, "yyyy-MM-dd".into());
        app.open_rf_custom(LongDate);
        assert_eq!(app.rf_pending.len(), 1);

        fx.fake_region().set_locale("en-US");
        rescan(&mut app, &ctx);

        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
        assert!(app.rf_custom_open.is_empty(), "{:?}", app.rf_custom_open);
        assert_eq!(app.last_notice(), app.tr.t("rf.locale_changed"));
        assert_eq!(app.rf_last_locale.as_deref(), Some("en-US"));

        // An open custom field alone is dropped too, and said.
        app.open_rf_custom(ShortDate);
        app.notify(kit::ToastKind::Info, "marker");
        fx.fake_region().set_locale("de-DE");
        rescan(&mut app, &ctx);
        assert!(app.rf_custom_open.is_empty(), "{:?}", app.rf_custom_open);
        assert_eq!(app.last_notice(), app.tr.t("rf.locale_changed"));

        // Nothing to drop: the locale changes silently (controller ruling).
        app.notify(kit::ToastKind::Info, "marker");
        fx.fake_region().set_locale("fr-FR");
        rescan(&mut app, &ctx);
        assert_eq!(app.rf_last_locale.as_deref(), Some("fr-FR"));
        assert_eq!(app.last_notice(), "marker");
    }

    #[test]
    fn the_first_scan_and_a_failed_locale_read_drop_nothing() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.notify(kit::ToastKind::Info, "marker");
        // A choice made before the first scan (as from an old session) is
        // kept by the first scan: there is no earlier locale.
        app.rf_pending = pending(&[(ListSeparator, ",")]);
        rescan(&mut app, &ctx);
        assert_eq!(app.last_notice(), "marker", "a toast after the first scan");
        assert_eq!(app.rf_pending, pending(&[(ListSeparator, ",")]));

        fx.fake_region().fail_locale(true);
        fx.fake_region().set_locale("en-US");
        rescan(&mut app, &ctx);
        assert_eq!(app.rf_pending, pending(&[(ListSeparator, ",")]));
        assert_eq!(app.rf_last_locale.as_deref(), Some("fr-FR"));
        assert_eq!(app.last_notice(), "marker");

        fx.fake_region().fail_locale(false);
        rescan(&mut app, &ctx);
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
        assert_eq!(app.last_notice(), app.tr.t("rf.locale_changed"));
        assert_eq!(app.rf_last_locale.as_deref(), Some("en-US"));
    }

    #[test]
    fn the_custom_field_stays_open_while_typing() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.open_rf_custom(ShortDate);

        // A fixed entry.
        app.set_rf_wanted(ShortDate, "dd/MM/yy".into());
        assert!(app.rf_custom_is_open(ShortDate));
        assert_eq!(app.rf_pending, pending(&[(ShortDate, "dd/MM/yy")]));
        // The live value: nothing pending, the field stays.
        app.set_rf_wanted(ShortDate, "dd/MM/yyyy".into());
        assert!(app.rf_pending.is_empty());
        assert!(app.rf_custom_is_open(ShortDate));
        // The same text again (a typed key at the cap): harmless.
        app.set_rf_wanted(ShortDate, "dd/MM/yyyy".into());
        assert!(app.rf_pending.is_empty());

        app.choose_rf_entry(ShortDate, "yyyy-MM-dd".into());
        assert!(!app.rf_custom_is_open(ShortDate));
        assert_eq!(app.rf_pending, pending(&[(ShortDate, "yyyy-MM-dd")]));
    }

    #[test]
    fn a_pending_picture_in_no_entry_opens_the_custom_field() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.set_rf_wanted(LongTime, "HH'h'mm".into());
        assert!(app.rf_custom_is_open(LongTime));

        // A fixed entry, the default and a symbol open nothing.
        fx.fake_region().put_default(ShortTime, "HH'h'mm");
        rescan(&mut app, &ctx);
        app.set_rf_wanted(ShortDate, "dd.MM.yyyy".into());
        app.set_rf_wanted(ShortTime, "HH'h'mm".into());
        app.set_rf_wanted(ListSeparator, ",".into());
        assert_eq!(app.rf_custom_open, BTreeSet::from([LongTime]));
    }

    #[test]
    fn a_choice_before_the_first_scan_or_on_a_locked_row_is_dropped() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.set_rf_wanted(ListSeparator, ",".into());
        assert!(app.rf_pending.is_empty(), "before any scan");
        fx.fake_region().fail_get(ShortDate);
        rescan(&mut app, &ctx);
        app.set_rf_wanted(ShortDate, "yyyy-MM-dd".into());
        assert!(app.rf_pending.is_empty(), "locked");
        assert_eq!(app.rf_display(ShortDate), None);
        assert_eq!(
            app.rf_display(LongDate).as_deref(),
            Some("dddd d MMMM yyyy")
        );
        app.set_rf_wanted(LongDate, "d MMMM yyyy".into());
        assert_eq!(app.rf_display(LongDate).as_deref(), Some("d MMMM yyyy"));
    }

    #[test]
    fn row_rules_mark_invalid_values_and_both_sides_of_a_pair() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        assert_eq!(app.rf_row_rule(ShortDate), None, "nothing pending");

        // Pending grouping "," against the live decimal ",".
        app.set_rf_wanted(GroupingSymbol, ",".into());
        assert_eq!(app.rf_row_rule(GroupingSymbol), Some(RfRule::SameSymbols));
        assert_eq!(app.rf_row_rule(DecimalSymbol), None, "not pending");
        assert!(app.rf_any_invalid());

        // Both sides pending, and equal: both are marked (ruling R3).
        app.set_rf_wanted(DecimalSymbol, ".".into());
        app.set_rf_wanted(GroupingSymbol, ".".into());
        assert_eq!(app.rf_row_rule(DecimalSymbol), Some(RfRule::SameSymbols));
        assert_eq!(app.rf_row_rule(GroupingSymbol), Some(RfRule::SameSymbols));
        // A value rule comes first.
        app.set_rf_wanted(DecimalSymbol, "5".into());
        assert_eq!(app.rf_row_rule(DecimalSymbol), Some(RfRule::Digit));
        assert_eq!(app.rf_row_rule(GroupingSymbol), None);
        app.discard_rf_changes();

        // The currency pair (P8): pending currency grouping "," against the
        // live currency decimal ",".
        app.set_rf_wanted(CurrencyGroupingSymbol, ",".into());
        assert_eq!(
            app.rf_row_rule(CurrencyGroupingSymbol),
            Some(RfRule::SameSymbols)
        );
        assert_eq!(app.rf_row_rule(CurrencyDecimalSymbol), None);
        app.discard_rf_changes();

        // A locked partner cannot be checked: Apply stays enabled (R9).
        fx.fake_region().fail_get(DecimalSymbol);
        rescan(&mut app, &ctx);
        app.set_rf_wanted(GroupingSymbol, ",".into());
        assert_eq!(app.rf_pending, pending(&[(GroupingSymbol, ",")]));
        assert_eq!(app.rf_row_rule(GroupingSymbol), None);
        assert!(!app.rf_any_invalid());
    }

    #[test]
    fn a_live_value_the_rules_refuse_never_blocks_apply() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        fx.fake_region().put(ShortTime, "h:mm tt;H:mm");
        fx.fake_region().put(ListSeparator, ";;;;");
        rescan(&mut app, &ctx);

        assert_eq!(app.rf_row_rule(ShortTime), None);
        assert_eq!(app.rf_row_rule(ListSeparator), None);
        assert!(!app.rf_any_invalid());
        assert_eq!(app.rf_changes(), []);
        assert_eq!(app.rf_display(ShortTime).as_deref(), Some("h:mm tt;H:mm"));
    }

    #[test]
    fn samples_use_the_live_symbol_while_the_pending_one_is_invalid() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert_eq!(app.rf_sample_symbol(DecimalSymbol), "", "before any scan");
        rescan(&mut app, &ctx);

        app.set_rf_wanted(DecimalSymbol, String::new());
        assert_eq!(app.rf_sample_symbol(DecimalSymbol), ",");
        app.set_rf_wanted(DecimalSymbol, "5".into());
        assert_eq!(app.rf_sample_symbol(DecimalSymbol), ",");
        app.set_rf_wanted(DecimalSymbol, ".".into());
        assert_eq!(app.rf_sample_symbol(DecimalSymbol), ".");
        assert_eq!(app.rf_sample_symbol(CurrencySymbol), "€");
    }

    #[test]
    fn the_preview_calls_windows_once_per_picture_until_the_next_scan() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        let fake = fx.fake_region();

        for _ in 0..2 {
            assert_eq!(
                app.rf_preview(PictureKind::Date, "yyyy"),
                Ok("date:yyyy".to_string())
            );
        }
        assert_eq!(fake.format_calls(), 1);

        fake.fail_format("bad");
        for _ in 0..2 {
            assert!(app.rf_preview(PictureKind::Date, "bad").is_err());
        }
        assert_eq!(fake.format_calls(), 2, "a failure is kept too");

        // A time list shows its first pattern; a date is never cut (P14).
        assert_eq!(
            app.rf_preview(PictureKind::Time, "HH:mm;H:mm"),
            Ok("time:HH:mm".to_string())
        );
        assert_eq!(
            app.rf_preview(PictureKind::Date, "dd';'MM"),
            Ok("date:dd';'MM".to_string())
        );
        assert_eq!(fake.format_calls(), 4);

        rescan(&mut app, &ctx);
        assert_eq!(
            app.rf_preview(PictureKind::Date, "yyyy"),
            Ok("date:yyyy".to_string())
        );
        assert_eq!(fake.format_calls(), 5, "asked again after the scan");
    }

    #[test]
    fn presets_fill_pending_only_and_skip_unusable_defaults() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        let tr = app.tr;

        app.apply_rf_preset(RfPreset::Iso);
        assert_eq!(app.rf_pending, pending(&[(ShortDate, "yyyy-MM-dd")]));
        assert!(app.rf_custom_open.is_empty());
        app.discard_rf_changes();

        let fake = fx.fake_region();
        fake.put_default(ShortTime, "HH:mm;H:mm");
        fake.fail_default(LongDate);
        fake.fail_get(AmSymbol);
        fake.put_default(AmSymbol, "AM");
        fake.put_default(ListSeparator, ",");
        rescan(&mut app, &ctx);
        app.notify(kit::ToastKind::Info, "marker");

        app.apply_rf_preset(RfPreset::Defaults);
        assert_eq!(app.rf_pending, pending(&[(ListSeparator, ",")]));
        assert_eq!(app.last_notice(), tr.t_args("rf.preset.skipped", &[&2]));
        assert_eq!(fake.sets(), [], "a preset never writes");

        // One skipped: the singular line.
        let fx = TempIcons::new(&[]);
        fx.fake_region().fail_default(LongDate);
        let mut app = scanned(&fx, &ctx);
        app.apply_rf_preset(RfPreset::Defaults);
        let one = tr.t("rf.preset.skipped_one");
        assert_eq!(app.last_notice(), one);
        assert!(one.starts_with("1 format kept"), "{one}");

        // Nothing skipped: no toast.
        let fx = TempIcons::new(&[]);
        let mut app = scanned(&fx, &ctx);
        app.notify(kit::ToastKind::Info, "marker");
        app.apply_rf_preset(RfPreset::Defaults);
        assert!(app.rf_pending.is_empty());
        assert_eq!(app.last_notice(), "marker");
    }

    #[test]
    fn the_iso_preset_never_fills_a_locked_row() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_region().fail_get(ShortDate);
        fx.fake_region().put(LongTime, "H:mm:ss");
        let mut app = scanned(&fx, &ctx);
        app.apply_rf_preset(RfPreset::Iso);
        assert_eq!(app.rf_pending, pending(&[(LongTime, "HH:mm:ss")]));
    }

    #[test]
    fn the_default_block_names_each_reason() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert_eq!(app.rf_default_block(ShortDate), None, "before any scan");
        let fake = fx.fake_region();
        fake.fail_default(LongDate);
        fake.put_default(ShortTime, "HH:mm;H:mm");
        fake.put_default(ListSeparator, ",");
        rescan(&mut app, &ctx);
        let tr = app.tr;

        assert_eq!(
            app.rf_default_block(ShortDate),
            Some(tr.t("rf.default_shown"))
        );
        let unreadable = app.rf_default_block(LongDate).expect("unreadable");
        assert!(unreadable.contains('5'), "{unreadable}");
        assert_eq!(unreadable, tr.t_args("rf.default_unreadable", &[&5]));
        assert_eq!(
            app.rf_default_block(ShortTime),
            Some(tr.t("rf.default_unusable"))
        );
        assert_eq!(app.rf_default_block(ListSeparator), None);
        // Picked: it is the shown value now.
        app.set_rf_wanted(ListSeparator, ",".into());
        assert_eq!(
            app.rf_default_block(ListSeparator),
            Some(tr.t("rf.default_shown"))
        );
    }

    #[test]
    fn discard_drops_choices_and_closes_custom_fields() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.open_rf_custom(ShortDate);
        app.set_rf_wanted(ShortDate, String::new());
        assert!(app.rf_any_invalid());

        app.discard_rf_changes();

        assert!(app.rf_pending.is_empty());
        assert!(app.rf_custom_open.is_empty());
        assert!(!app.rf_any_invalid());
    }

    #[test]
    fn changes_are_empty_before_the_first_scan_and_for_the_wrong_account() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.rf_pending = pending(&[(ListSeparator, ",")]);
        assert_eq!(app.rf_changes(), []);
        assert_eq!(app.rf_pending_count(), 0);

        rescan(&mut app, &ctx);
        app.set_rf_wanted(ShortDate, "yyyy-MM-dd".into());
        assert_eq!(
            app.rf_changes(),
            [
                RfChange {
                    id: ShortDate,
                    value: "yyyy-MM-dd".into()
                },
                RfChange {
                    id: ListSeparator,
                    value: ",".into()
                }
            ],
            "in catalog order"
        );
        assert_eq!(app.rf_pending_count(), 2);

        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        rescan(&mut app, &ctx);
        assert_eq!(app.rf_changes(), []);
        assert_eq!(app.rf_pending_count(), 0);
        assert_eq!(app.rf_pending.len(), 2, "the choices are kept");
    }

    #[test]
    fn the_original_is_this_users_snapshot() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        let original = |v: &str| RegionOriginal {
            value: v.into(),
            locale: "fr-FR".into(),
        };
        assert_eq!(app.rf_original(ShortDate), None);
        app.rf_store
            .record_first("OTHER\\user", "short_date", "x", original("d/M/yyyy"));
        assert_eq!(app.rf_original(ShortDate), None, "another user's");
        app.rf_store
            .record_first("TEST\\user", "short_date", "x", original("dd/MM/yyyy"));
        assert_eq!(app.rf_original(ShortDate), Some(&original("dd/MM/yyyy")));
    }

    #[test]
    fn a_slot_is_named_by_its_title_or_its_raw_key() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let app = fx.app(&ctx);
        assert_eq!(app.rf_slot_name("list_separator"), "List separator");
        assert_eq!(app.rf_slot_name("sdate"), "sdate");
    }
}
