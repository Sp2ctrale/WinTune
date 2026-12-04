//! Accessibility keys: the background scan that reads the four structures
//! and the two values, the values picked but not applied yet, the "Turn off
//! all shortcuts" preset, the row rules and the Filter Keys warning. Apply
//! itself is `jobs::start_ak_apply`, one job with the pending values.

use super::{kit, WinTuneApp};
use crate::accessibility_keys::{
    check_value, load_ak_store, scan_accessibility_keys, AkBackupStore, AkChange, AkId, AkRule,
    AkScan, AkValue, Block, BlockValue,
};
use crate::i18n::messages;
use crate::tasks::{BackgroundJob, JobPoll};
use eframe::egui;

pub(super) type AkScanJob = BackgroundJob<AkScan>;

/// The four rows "Turn off all shortcuts" changes (spec 5.8).
const SHORTCUTS: [AkId; 4] = [
    AkId::StickyShortcut,
    AkId::FilterShortcut,
    AkId::ToggleShortcut,
    AkId::MouseShortcut,
];

impl WinTuneApp {
    pub(super) fn reload_ak_store(&mut self) {
        match load_ak_store(&self.env.ak_store_path) {
            Ok(store) => {
                self.ak_store = store;
                self.ak_store_error = None;
            }
            Err(e) => {
                self.ak_store = AkBackupStore::default();
                let text = messages::load_error(self.tr, &e);
                self.notify(kit::ToastKind::Error, text);
                self.ak_store_error = Some(e);
            }
        }
    }

    /// Schedules a scan; it starts as soon as no job is running.
    pub(super) fn request_ak_scan(&mut self) {
        self.ak_scan_needed = true;
    }

    /// Called every frame: collects a finished scan and starts a pending one.
    /// The last result stays shown while the next scan runs.
    pub(super) fn pump_ak_scan(&mut self, ctx: &egui::Context) {
        if let Some(job) = self.ak_scan_job.as_mut() {
            match job.poll() {
                JobPoll::Running => return,
                JobPoll::Finished(scan) => {
                    // A value the live one already matches (applied by a
                    // partial Apply, or changed by a hot key or in Settings),
                    // or of a structure Windows could not read (a locked
                    // row, ruling R6), is no longer pending.
                    self.ak_pending
                        .retain(|&id, wanted| scan.live(id).is_some_and(|live| live != *wanted));
                    self.ak_scan = Some(scan);
                }
                JobPoll::Panicked(msg) => {
                    let text = self.tr.t_args("ak.scan_failed", &[&msg]);
                    self.notify(kit::ToastKind::Error, text);
                }
            }
            self.ak_scan_job = None;
        }

        // Reading while a job writes would show transient values.
        if !self.ak_scan_needed || self.is_busy() {
            return;
        }
        self.ak_scan_needed = false;

        let env = self.env.clone();
        let repaint_ctx = ctx.clone();
        self.ak_scan_job = Some(BackgroundJob::spawn(
            "Reading the accessibility keys",
            move || repaint_ctx.request_repaint(),
            move |_| scan_accessibility_keys(&*env.access_keys, &*env.input_account),
        ));
    }

    /// The live value of `id`, `None` before the first scan and for a row
    /// whose structure Windows could not read.
    pub(super) fn ak_live(&self, id: AkId) -> Option<AkValue> {
        self.ak_scan.as_ref()?.live(id)
    }

    /// The value the page shows: the pending one, else the live one. `None`
    /// before the first scan and for a locked row.
    pub(super) fn ak_display(&self, id: AkId) -> Option<AkValue> {
        let live = self.ak_live(id)?;
        Some(self.ak_pending.get(&id).copied().unwrap_or(live))
    }

    /// The value this user had before WinTune first changed `id`.
    pub(super) fn ak_original(&self, id: AkId) -> Option<AkValue> {
        self.ak_store
            .original(&self.env.user_label, id.key())
            .copied()
    }

    /// Whether the last scan could not read the structure or value of `id`
    /// (its control is disabled). False before the first scan.
    pub(super) fn ak_locked(&self, id: AkId) -> bool {
        self.ak_scan
            .as_ref()
            .is_some_and(|scan| scan.read_error(id).is_some())
    }

    /// Records a value; one equal to the live value is no pending change.
    /// Nothing happens before the first scan or on a locked row.
    pub(super) fn set_ak_wanted(&mut self, id: AkId, v: AkValue) {
        let Some(live) = self.ak_live(id) else {
            return;
        };
        if v == live {
            self.ak_pending.remove(&id);
        } else {
            self.ak_pending.insert(id, v);
        }
    }

    /// The rule the pending value of `id` breaks, `None` when there is no
    /// pending value or it may be written. A live value is never checked
    /// (spec 5.6).
    pub(super) fn ak_row_rule(&self, id: AkId) -> Option<AkRule> {
        check_value(id, self.ak_pending.get(&id)?)
    }

    /// Whether any pending value breaks a rule: Apply is disabled.
    pub(super) fn ak_any_invalid(&self) -> bool {
        self.ak_pending
            .keys()
            .any(|&id| self.ak_row_rule(id).is_some())
    }

    /// "Turn off all shortcuts" (spec 5.8, ruling R5): each of the four
    /// shortcut rows shown on and not locked is wanted off, which clears a
    /// pending "on" over a live off. No other row changes; nothing is
    /// written until Apply.
    pub(super) fn apply_ak_shortcuts_off(&mut self) {
        for id in SHORTCUTS {
            if !self.ak_locked(id) && self.ak_display(id) == Some(AkValue::Flag(true)) {
                self.set_ak_wanted(id, AkValue::Flag(false));
            }
        }
    }

    /// Whether the Filter Keys shortcut row shows its note (spec 5.7):
    /// Filter Keys shown on, and its shortcut pending off.
    pub(super) fn ak_filter_note(&self) -> bool {
        self.ak_display(AkId::FilterKeys) == Some(AkValue::Flag(true))
            && self.ak_pending.get(&AkId::FilterShortcut) == Some(&AkValue::Flag(false))
    }

    /// Whether Apply asks first (spec 5.7): Filter Keys pending on while it
    /// is live off.
    pub(super) fn ak_needs_filter_confirm(&self) -> bool {
        self.ak_pending.get(&AkId::FilterKeys) == Some(&AkValue::Flag(true))
            && self.ak_live(AkId::FilterKeys) == Some(AkValue::Flag(false))
    }

    /// The Filter Keys warning of an Apply: the shortcut as the page shows it
    /// (pending, else live) is what Windows will have after the Apply.
    pub(super) fn ak_filter_warning(&self) -> String {
        self.ak_filter_warning_for(self.ak_display(AkId::FilterShortcut))
    }

    /// The Filter Keys warning (spec 5.7, ruling R3): the generic line, the
    /// timings the last scan read (the bounce time alone when it is set,
    /// else each of wait, delay and repeat that is not 0), then how to turn
    /// it off: the right Shift shortcut when `shortcut` (its value after the
    /// job) is on, else this page or Settings (also when it is unknown).
    pub(super) fn ak_filter_warning_for(&self, shortcut: Option<AkValue>) -> String {
        let tr = self.tr;
        let mut lines = vec![tr.t("ak.confirm.filter_on.intro")];
        let timings = self
            .ak_scan
            .as_ref()
            .and_then(|scan| scan.block(Block::FilterKeys));
        if let Some(&BlockValue::Filter {
            wait,
            delay,
            repeat,
            bounce,
            ..
        }) = timings
        {
            if bounce != 0 {
                let s = messages::ak_seconds(tr, bounce);
                lines.push(tr.t_args("ak.confirm.filter_on.bounce", &[&s]));
            } else {
                if wait != 0 {
                    let s = messages::ak_seconds(tr, wait);
                    lines.push(tr.t_args("ak.confirm.filter_on.wait", &[&s]));
                }
                if delay != 0 {
                    let s = messages::ak_seconds(tr, delay);
                    lines.push(tr.t_args("ak.confirm.filter_on.delay", &[&s]));
                }
                if repeat != 0 {
                    let s = messages::ak_seconds(tr, repeat);
                    lines.push(tr.t_args("ak.confirm.filter_on.repeat", &[&s]));
                }
            }
        }
        if shortcut == Some(AkValue::Flag(true)) {
            lines.push(tr.t("ak.confirm.filter_on.shortcut"));
        } else {
            lines.push(tr.t("ak.confirm.filter_on.shortcut_off"));
        }
        lines.join(" ")
    }

    /// The changes Apply writes, in catalog order: one per pending value of
    /// a row the last scan read and whose live value differs. Empty before
    /// the first scan and while WinTune runs as another account than the
    /// session's.
    pub(super) fn ak_changes(&self) -> Vec<AkChange> {
        let Some(scan) = self.ak_scan.as_ref().filter(|s| s.account_ok()) else {
            return Vec::new();
        };
        self.ak_pending
            .iter()
            .filter(|&(&id, wanted)| scan.live(id).is_some_and(|live| live != *wanted))
            .map(|(&id, &value)| AkChange { id, value })
            .collect()
    }

    pub(super) fn ak_pending_count(&self) -> usize {
        self.ak_changes().len()
    }

    /// "Discard": forgets the pending values.
    pub(super) fn discard_ak_changes(&mut self) {
        self.ak_pending.clear();
    }

    /// How the UI names a saved setting (as in History's saved originals):
    /// its title, else the raw key of a setting this version does not know.
    pub(super) fn ak_slot_name(&self, key: &str) -> String {
        match AkId::from_key(key) {
            Some(id) => messages::ak_title(self.tr, id),
            None => key.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::accessibility_keys::AkId::*;
    use crate::accessibility_keys::AkValue::*;
    use crate::accessibility_keys::{AccountCheck, AkCall};
    use egui::RawInput;
    use std::collections::BTreeMap;

    const MOUSE_SEED: BlockValue = BlockValue::Mouse {
        flags: 0x1000003E,
        max_speed: 80,
        time_to_max: 3000,
        ctrl_speed: 0,
        reserved1: 0,
        reserved2: 0,
    };

    fn filter(flags: u32, wait: u32, delay: u32, repeat: u32, bounce: u32) -> BlockValue {
        BlockValue::Filter {
            flags,
            wait,
            delay,
            repeat,
            bounce,
        }
    }

    fn scanned(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        rescan(&mut app, ctx);
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_ak_scan();
        run_until_ak_scanned(app, ctx);
    }

    /// The text of `key` before its `{0}`: enough to find the line.
    fn stem(app: &WinTuneApp, key: &str) -> String {
        let text = app.tr.t(key);
        text.split("{0}").next().unwrap().to_string()
    }

    #[test]
    fn the_scan_runs_in_background_and_waits_for_jobs() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert!(app.ak_scan.is_none());
        let release = hold_job(&mut app);

        app.request_ak_scan();
        frame(&mut app, &ctx, RawInput::default());
        assert!(app.ak_scan_job.is_none(), "scan started during a job");
        assert!(app.ak_scan_needed);
        assert_eq!(fx.fake_access_keys().calls(), [], "read during a job");

        release.send(()).unwrap();
        run_until_idle(&mut app, &ctx);
        run_until_ak_scanned(&mut app, &ctx);
        let scan = app.ak_scan.as_ref().expect("scanned");
        assert!(scan.account_ok());
        assert_eq!(
            fx.fake_access_keys().calls(),
            Block::ALL.map(AkCall::Get).to_vec(),
            "one GET per block, never a SET"
        );
    }

    #[test]
    fn a_panicking_scan_is_a_toast() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_scan_job = Some(BackgroundJob::spawn(
            "Reading the accessibility keys",
            || {},
            |_| -> AkScan { panic!("boom") },
        ));
        run_until_ak_scanned(&mut app, &ctx);
        assert!(
            app.last_notice()
                .starts_with("Could not read the accessibility settings: "),
            "{}",
            app.last_notice()
        );
        assert!(app.ak_scan.is_none());
    }

    #[test]
    fn a_scan_drops_choices_the_live_value_matches_or_cannot_read() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_pending.insert(StickyShortcut, Flag(false));
        app.ak_pending.insert(FilterBeep, Flag(false));
        app.ak_pending.insert(MouseSpeed, Number(120));
        // Settings turned the shortcut off itself; the Filter Keys read fails.
        fx.fake_access_keys()
            .put(BlockValue::Sticky { flags: 0x1FA });
        fx.fake_access_keys().fail_get(Block::FilterKeys);

        rescan(&mut app, &ctx);

        assert_eq!(app.ak_pending, BTreeMap::from([(MouseSpeed, Number(120))]));
    }

    #[test]
    fn a_choice_before_the_first_scan_or_on_a_locked_row_is_ignored() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.set_ak_wanted(MouseSpeed, Number(120));
        assert!(app.ak_pending.is_empty(), "before any scan");
        assert_eq!(app.ak_display(MouseSpeed), None);
        assert!(!app.ak_locked(MouseSpeed), "not read yet is not locked");

        fx.fake_access_keys().fail_get(Block::MouseKeys);
        rescan(&mut app, &ctx);
        assert!(app.ak_locked(MouseSpeed));
        assert!(app.ak_locked(MouseKeys));
        assert!(!app.ak_locked(StickyKeys));
        app.set_ak_wanted(MouseSpeed, Number(120));
        assert!(app.ak_pending.is_empty(), "locked");
        assert_eq!(app.ak_display(MouseSpeed), None);

        assert_eq!(app.ak_display(StickyShortcut), Some(Flag(true)));
        app.set_ak_wanted(StickyShortcut, Flag(false));
        assert_eq!(app.ak_display(StickyShortcut), Some(Flag(false)));
        assert_eq!(app.ak_pending.len(), 1);
        // Back to the live value: nothing is pending.
        app.set_ak_wanted(StickyShortcut, Flag(true));
        assert!(app.ak_pending.is_empty());
    }

    #[test]
    fn the_original_is_this_users_snapshot() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert_eq!(app.ak_original(MouseSpeed), None);
        app.ak_store
            .record_first("OTHER\\user", "mouse_speed", "x", Number(7));
        assert_eq!(app.ak_original(MouseSpeed), None, "another user's");
        app.ak_store
            .record_first("TEST\\user", "mouse_speed", "x", Number(80));
        assert_eq!(app.ak_original(MouseSpeed), Some(Number(80)));
    }

    #[test]
    fn the_preset_turns_off_only_shortcuts_shown_on() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_access_keys();
        // Toggle Keys and Filter Keys shortcuts live off; Mouse Keys unread.
        fake.put(BlockValue::Toggle { flags: 0x3A });
        fake.put(filter(0x7A, 1000, 1000, 500, 0));
        fake.fail_get(Block::MouseKeys);
        let mut app = scanned(&fx, &ctx);
        // A pending "on" over a live off (ruling R5).
        app.set_ak_wanted(FilterShortcut, Flag(true));
        assert_eq!(app.ak_pending.len(), 1);

        app.apply_ak_shortcuts_off();

        assert_eq!(
            app.ak_pending,
            BTreeMap::from([(StickyShortcut, Flag(false))])
        );
        assert_eq!(fake.sets(), [], "a preset never writes");
    }

    #[test]
    fn the_preset_never_touches_another_row() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.set_ak_wanted(StickyKeys, Flag(true));
        app.set_ak_wanted(MouseSpeed, Number(120));

        app.apply_ak_shortcuts_off();

        assert_eq!(
            app.ak_pending,
            BTreeMap::from([
                (StickyKeys, Flag(true)),
                (StickyShortcut, Flag(false)),
                (FilterShortcut, Flag(false)),
                (ToggleShortcut, Flag(false)),
                (MouseShortcut, Flag(false)),
                (MouseSpeed, Number(120)),
            ])
        );
    }

    #[test]
    fn a_live_value_outside_the_range_never_blocks_apply() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_access_keys();
        let BlockValue::Mouse {
            flags,
            ctrl_speed,
            reserved1,
            reserved2,
            ..
        } = MOUSE_SEED
        else {
            unreachable!()
        };
        fake.put(BlockValue::Mouse {
            flags,
            max_speed: 400,
            time_to_max: 3333,
            ctrl_speed,
            reserved1,
            reserved2,
        });
        fake.put(BlockValue::Duration(0));
        let mut app = scanned(&fx, &ctx);

        for id in [MouseSpeed, MouseAcceleration, NotificationTime] {
            assert_eq!(app.ak_row_rule(id), None, "{id:?}");
        }
        assert!(!app.ak_any_invalid());
        assert_eq!(app.ak_changes(), []);
        assert_eq!(app.ak_display(MouseSpeed), Some(Number(400)));

        app.set_ak_wanted(MouseSpeed, Number(361));
        assert_eq!(
            app.ak_row_rule(MouseSpeed),
            Some(AkRule::OutOfRange { min: 10, max: 360 })
        );
        assert!(app.ak_any_invalid());
        app.set_ak_wanted(MouseSpeed, Number(360));
        assert_eq!(app.ak_row_rule(MouseSpeed), None);
        assert!(!app.ak_any_invalid());
    }

    #[test]
    fn the_filter_warning_follows_the_timings() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_access_keys();
        let mut app = scanned(&fx, &ctx);
        let tr = app.tr;
        let (wait, delay, repeat, bounce) = (
            stem(&app, "ak.confirm.filter_on.wait"),
            stem(&app, "ak.confirm.filter_on.delay"),
            stem(&app, "ak.confirm.filter_on.repeat"),
            stem(&app, "ak.confirm.filter_on.bounce"),
        );
        let intro = tr.t("ak.confirm.filter_on.intro");
        let shortcut = tr.t("ak.confirm.filter_on.shortcut");
        let shortcut_off = tr.t("ak.confirm.filter_on.shortcut_off");

        // The seed: held 1.0 s, repeat after 1.0 s, then every 0.5 s.
        let text = app.ak_filter_warning();
        assert_eq!(
            text,
            [
                intro.clone(),
                tr.t_args("ak.confirm.filter_on.wait", &[&"1.0 s"]),
                tr.t_args("ak.confirm.filter_on.delay", &[&"1.0 s"]),
                tr.t_args("ak.confirm.filter_on.repeat", &[&"0.5 s"]),
                shortcut.clone(),
            ]
            .join(" ")
        );
        assert!(!text.contains(&bounce), "{text}");

        // A zero clause is left out (ruling R3).
        fake.put(filter(0x7E, 0, 1000, 0, 0));
        rescan(&mut app, &ctx);
        let text = app.ak_filter_warning();
        assert!(text.contains(&delay), "{text}");
        assert!(!text.contains(&wait), "{text}");
        assert!(!text.contains(&repeat), "{text}");

        // All three zero: the generic line and the shortcut line only.
        fake.put(filter(0x7E, 0, 0, 0, 0));
        rescan(&mut app, &ctx);
        assert_eq!(app.ak_filter_warning(), format!("{intro} {shortcut}"));

        // A bounce time names only itself.
        fake.put(filter(0x7E, 1000, 1000, 500, 300));
        rescan(&mut app, &ctx);
        let text = app.ak_filter_warning();
        assert!(
            text.contains(&tr.t_args("ak.confirm.filter_on.bounce", &[&"0.3 s"])),
            "{text}"
        );
        for clause in [&wait, &delay, &repeat] {
            assert!(!text.contains(clause.as_str()), "{text}");
        }

        // The shortcut pending off: the other line.
        app.set_ak_wanted(FilterShortcut, Flag(false));
        let text = app.ak_filter_warning();
        assert!(text.ends_with(&shortcut_off), "{text}");
        assert!(!text.contains(&shortcut), "{text}");

        // French writes the decimal comma (ruling R9).
        app.discard_ak_changes();
        fake.put(filter(0x7E, 1000, 1000, 500, 0));
        rescan(&mut app, &ctx);
        app.set_language("fr");
        let text = app.ak_filter_warning();
        assert!(text.contains("1,0 s"), "{text}");
        assert!(text.contains("0,5 s"), "{text}");
        assert!(!text.contains("1.0 s"), "{text}");
    }

    /// The shortcut line names the feature it turns off: after the timing
    /// lines, a bare "it" / "les" would read as "the keys" (T5-M1).
    #[test]
    fn the_shortcut_line_names_filter_keys() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        assert_eq!(
            app.tr.t("ak.confirm.filter_on.shortcut"),
            "Turn Filter Keys off on this page, or hold right Shift for 8 seconds."
        );
        app.set_language("fr");
        assert_eq!(
            app.tr.t("ak.confirm.filter_on.shortcut"),
            "D\u{e9}sactivez les touches filtres sur cette page, ou maintenez Maj droite 8 secondes."
        );
    }

    #[test]
    fn the_filter_warning_without_timings_is_the_generic_line() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_access_keys().fail_get(Block::FilterKeys);
        let mut app = scanned(&fx, &ctx);
        let tr = app.tr;
        let generic = format!(
            "{} {}",
            tr.t("ak.confirm.filter_on.intro"),
            tr.t("ak.confirm.filter_on.shortcut_off")
        );
        assert_eq!(app.ak_filter_warning(), generic);
        assert!(!generic.contains('0'), "{generic}");

        app.ak_scan = None;
        assert_eq!(app.ak_filter_warning(), generic);
    }

    #[test]
    fn the_filter_note_and_confirm_conditions() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        assert!(!app.ak_needs_filter_confirm());
        assert!(!app.ak_filter_note());

        app.set_ak_wanted(FilterKeys, Flag(true));
        assert!(app.ak_needs_filter_confirm());
        assert!(!app.ak_filter_note());

        app.set_ak_wanted(FilterShortcut, Flag(false));
        assert!(app.ak_filter_note());

        // Filter Keys back to its live off: no note, no question.
        app.set_ak_wanted(FilterKeys, Flag(false));
        assert!(!app.ak_needs_filter_confirm());
        assert!(!app.ak_filter_note());

        // Live on: the note shows, and turning it on again asks nothing.
        fx.fake_access_keys().put(filter(0x7F, 1000, 1000, 500, 0));
        rescan(&mut app, &ctx);
        assert_eq!(app.ak_pending.get(&FilterShortcut), Some(&Flag(false)));
        assert!(app.ak_filter_note());
        assert!(!app.ak_needs_filter_confirm());
    }

    #[test]
    fn changes_are_empty_before_the_first_scan_and_for_the_wrong_account() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_pending.insert(MouseSpeed, Number(120));
        assert_eq!(app.ak_changes(), []);
        assert_eq!(app.ak_pending_count(), 0);

        rescan(&mut app, &ctx);
        app.set_ak_wanted(StickyShortcut, Flag(false));
        assert_eq!(
            app.ak_changes(),
            [
                AkChange {
                    id: StickyShortcut,
                    value: Flag(false)
                },
                AkChange {
                    id: MouseSpeed,
                    value: Number(120)
                }
            ],
            "in catalog order"
        );
        assert_eq!(app.ak_pending_count(), 2);

        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        rescan(&mut app, &ctx);
        assert_eq!(app.ak_changes(), []);
        assert_eq!(app.ak_pending_count(), 0);
        assert_eq!(app.ak_pending.len(), 2, "the choices are kept");

        app.discard_ak_changes();
        assert!(app.ak_pending.is_empty());
    }

    #[test]
    fn a_slot_is_named_by_its_title_or_its_raw_key() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let app = fx.app(&ctx);
        assert_eq!(app.ak_slot_name("mouse_speed"), "Pointer top speed");
        assert_eq!(app.ak_slot_name("sticky"), "sticky");
    }
}
