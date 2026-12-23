//! Sync: cloud sync's pieces (`crate::cloud::ui`) and the status components they are built from
//! (`design::status`): Settings › Sync in each state, folder rows in each sync state, the sidebar's
//! marks and the dot's explanation, the conflict bar, then Progress / Avatar / Spinner / StatusDot /
//! Notice on their own. Made-up data (`Cloud::sample`); a click says what it would do.

use super::*;
use crate::cloud::Cloud;
use crate::cloud::ui::{Act, OnAct, conflict, e2ee, page, sidebar};
use crate::design::{Avatar, Card, Notice, Progress, Separator, Spinner, StatusDot};
use fdl_core::remote::cloud::status::*;

type Cx<'a> = Context<'a, Gallery>;

const STATES: [(&str, &str); 29] = [("sync-off", "Sync off"), ("signed-out", "Signed out"), ("closed-beta", "Not on the test list"), ("signing-in", "Signing in"), ("synced", "Synced"), ("syncing", "Syncing"), ("attention", "Needs attention"), ("offline", "Offline"), ("full", "Storage full"), ("expired", "Session expired"), ("e2ee", "New device asking"), ("e2ee-allowing", "Check the digits"), ("e2ee-qr", "Show QR Code"), ("e2ee-waiting", "This device waiting"), ("e2ee-browser", "Web waiting"), ("e2ee-first", "Web: open the app first"), ("e2ee-several", "Several requests"),
    ("own-setup", "Your own server"), ("own-token", "Waiting for a token"), ("own-deploying", "Deploying"), ("own-connected", "Connected"), ("own-link", "Add a device"),
    ("own-known", "Connected before"), ("own-address", "Address only"), ("own-address-cf", "Address only · authorized"), ("own-recover", "Recovering: waiting for a token"), ("own-keep", "Deployed: keep the link"), ("own-gone", "Disconnected"), ("own-bad", "Link not recognized")];

fn sample(state: &str) -> CloudStatus {
    if let Some(own) = state.strip_prefix("own-") {
        if own == "setup" { return CloudStatus { setup: Some(Setup::Choose), ..Default::default() } }
        if own == "token" { return CloudStatus { setup: Some(Setup::Token { china: true, recover: None }), ..Default::default() } }
        if own == "deploying" { return CloudStatus { setup: Some(Setup::Deploying { step: 3, of: 6 }), ..Default::default() } }
        let addr = "https://quiet-sync.han.workers.dev";
        if own == "known" { return CloudStatus { setup: Some(Setup::Choose), known: vec![addr.into(), "https://sync.han.example".into()], ..Default::default() } }
        if own == "address" || own == "address-cf" { return CloudStatus { setup: Some(Setup::Address { base: addr.into(), cloudflare: own == "address-cf" }), ..Default::default() } }
        if own == "recover" { return CloudStatus { setup: Some(Setup::Token { china: false, recover: Some(addr.into()) }), ..Default::default() } }
        if own == "bad" { return CloudStatus { setup: Some(Setup::Failed { message: crate::cloud::ui::own::not_a_link().into() }), ..Default::default() } }
        let mut s = Cloud::sample("synced");
        s.account = AccountState::SignedIn { email: String::new(), name: "MoonNotes".into(), picture: None };
        s.usage = Some(fdl_core::remote::cloud::api::Usage { current: 312 << 20, history: 41 << 20, quota: 4 << 30, pending: 0 });
        s.sign_ins.clear();
        s.server = Some(OwnServer { base: "https://quiet-sync.han.workers.dev".into(), info: Some(fdl_core::remote::cloud::api::ServerInfo { version: "0.2.2".into(), storage: "do".into(), region: "apac".into(), key: "set".into(), quota: 4 << 30 }), cloudflare: true });
        if own == "keep" { s.setup = Some(Setup::Keep { link: "https://quiet-sync.han.workers.dev/pair#qk_5k2m7q3x9w4z6v8t2r5n7p3c4d6f8h2j4k6m8n2p4q6r8s".into(), app_link: "moonnotes://open?view=sync&connect=https%3A%2F%2Fquiet-sync.han.workers.dev%2Fpair%23qk_5k2m7q3x9w4z6v8t2r5n7p3c4d6f8h2j4k6m8n2p4q6r8s".into() }) }
        if own == "gone" { s.account = AccountState::Expired { email: String::new() }; for f in s.folders.iter_mut().filter(|f| f.library.is_some()) { f.state = SyncState::Attention(Reason::SignIn) } }
        if own == "link" { s.setup = Some(Setup::Link { link: "https://quiet-sync.han.workers.dev/pair#qp_5k2m7q3x9w4z6v8t2r5n7p3c4d".into(), app_link: "moonnotes://open?view=sync&connect=https%3A%2F%2Fquiet-sync.han.workers.dev%2Fpair%23qp_5k2m7q3x9w4z6v8t2r5n7p3c4d".into(), expires: Some(fdl_core::remote::cloud::now() + 600_000), key: false }) }
        return s;
    }
    if state == "expired" {
        let mut s = Cloud::sample("synced");
        s.account = AccountState::Expired { email: "han.meimei@example.com".into() };
        for f in s.folders.iter_mut().filter(|f| f.library.is_some()) { f.state = SyncState::Attention(Reason::SignIn) }
        return s;
    }
    let mut s = Cloud::sample(state);
    // Synced with edits to review (Settings › Sync › Edits to review): one from another device, one the other way
    // round, one whose file was deleted since
    if state == "synced" && let Some(f) = s.folders.iter_mut().find(|f| f.library.is_some()) {
        let now = fdl_core::remote::cloud::now();
        let p = |path: &str, device: &str, reverse: bool, gone: bool, places: usize, ago: u64| fdl_core::remote::cloud::conflict::Pending { record: format!("{path}.json").into(), path: path.into(), device: device.into(), time: now - ago, places, reverse, outside: false, gone };
        let list = vec![p("Thesis/Evidence Board.xml", "Han’s iPad", false, false, 2, 3_600_000), p("Heart/Harvey’s Argument, Mapped.xml", "Han’s iPhone", true, false, 1, 86_400_000), p("Weekly/2026-12-01.md", "Office PC", false, true, 1, 2 * 86_400_000)];
        f.conflicts = list.len();
        s.pending.insert(f.key.clone(), list);
    }
    s
}

/// Acts only say what they would do.
fn on(cx: &mut Cx) -> OnAct {
    let me = cx.entity().downgrade();
    std::rc::Rc::new(move |act: Act, _, cx| { let _ = me.update(cx, |g, cx| g.say(format!("{act:?}"), cx)); })
}

fn folder(key: &str, name: &str, state: SyncState) -> FolderSync { FolderSync { key: key.into(), name: name.into(), library: Some(format!("lib-{key}")), state, conflicts: 0 } }

fn bar(place: conflict::Place, theirs: &str, places: usize) -> conflict::Bar {
    conflict::Bar { record: "record.json".into(), device: "Han’s iPad".into(), place, theirs: theirs.into(), places, reverse: false, outside: false, stale: false }
}

pub fn sync(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let on = on(cx);
    let now = fdl_core::remote::cloud::now();
    let picked = g.at(("sync-state", 0)).min(STATES.len() - 1);
    // two rows, MoonNotes's service and a server of one's own: one would run past the window
    let (mut seg, mut own) = (Segmented::new("sync-states"), Segmented::new("sync-own-states"));
    for (i, (key, label)) in STATES.iter().enumerate() {
        let s = Segment::new(("sync-st", i), *label).selected(picked == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(("sync-state", 0), i); }));
        if key.starts_with("own-") { own = own.child(s) } else { seg = seg.child(s) }
    }
    // the home, or one of its pages (the folded rows open on the home)
    const SUBS: [(Option<page::Sub>, &str); 7] = [(None, "Home"), (Some(page::Sub::SignIns), "Ways to sign in"), (Some(page::Sub::Devices), "Where you’re signed in"), (Some(page::Sub::Space), "Cloud storage"), (Some(page::Sub::Export), "Export your data"), (Some(page::Sub::Conflicts), "Edits to review"), (Some(page::Sub::Encryption), "End-to-end encrypted")];
    let sub = g.at(("sync-sub", 0)).min(SUBS.len() - 1);
    let mut subs = Segmented::new("sync-subs");
    for (i, (_, label)) in SUBS.iter().enumerate() {
        subs = subs.child(Segment::new(("sync-sub", i), *label).selected(sub == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(("sync-sub", 0), i); })));
    }
    let view = page::View { sub: SUBS[sub].0, elsewhere: true, deleted: true };
    let live = div().flex().flex_col().gap(px(16.)).child(seg).child(own).child(subs)
        .child(div().w(px(640.)).child(page::page(&sample(STATES[picked].0), view, &on, None, None)));

    // every sync state of a folder's row
    let states = vec![
        folder("a", "MoonNotes Notes", SyncState::Synced { at: now - 120_000 }),
        FolderSync { conflicts: 2, ..folder("b", "Work", SyncState::Synced { at: now - 3 * 3_600_000 }) },
        folder("c", "Archive", SyncState::Syncing { phase: Phase::FirstUpload, done: 312, total: 2048, bytes: None }),
        folder("d", "Photos", SyncState::Syncing { phase: Phase::Downloading, done: 3, total: 12, bytes: None }),
        folder("e", "Videos", SyncState::Syncing { phase: Phase::Uploading, done: 0, total: 1, bytes: Some((420 << 20, 900 << 20)) }),
        folder("f", "Research", SyncState::Syncing { phase: Phase::Checking, done: 0, total: 0, bytes: None }),
        folder("g", "Travel", SyncState::Paused { done: 800, total: 2048 }),
        folder("h", "Recipes", SyncState::Offline),
        FolderSync { library: None, ..folder("i", "Scratch", SyncState::Off) },
    ];
    let reasons = vec![
        Reason::QuotaFull, Reason::TooLarge { files: vec![("videos/demo.mov".into(), 3 << 30)] }, Reason::TooLarge { files: vec![("a.mov".into(), 3 << 30), ("b.mov".into(), 2 << 30)] },
        Reason::BadNames { files: vec!["Plan: Q1?.md".into()] }, Reason::Missing { files: vec![("pictures/IMG_0745.heic".into(), fdl_core::remote::engine::Why::Failed("timed out".into()))] },
        Reason::Missing { files: vec![("a.mov".into(), fdl_core::remote::engine::Why::Gone), ("b:c.md".into(), fdl_core::remote::engine::Why::Unwritable("invalid name".into()))] }, Reason::SignIn, Reason::Upgrade, Reason::FirstChoice, Reason::LibraryGone, Reason::OtherSync, Reason::LocalOnly,
        Reason::Local { message: "Permission denied".into() }, Reason::Other { message: "The service is busy".into() },
    ];
    let quota = 2u64 << 30;
    let rows = |list: Vec<FolderSync>, id: &'static str| {
        let n = list.len();
        let mut c = Card::new(id).w(px(640.));
        for (i, f) in list.iter().enumerate() { // in another sync service already: iCloud on, Dropbox off
            let drive = match f.key.as_str() { "a" => Some("icloud"), "i" => Some("dropbox"), _ => None };
            c = c.child(page::folder_row(f, true, &on, None, drive, false, i == 0)); if i + 1 < n { c = c.child(Separator::new()); } }
        c
    };
    let attention: Vec<FolderSync> = reasons.into_iter().enumerate().map(|(i, r)| folder(&format!("r{i}"), "MoonNotes Notes", SyncState::Attention(r))).collect();

    // the sidebar's heading with its mark
    let heading = |f: &FolderSync| div().w(px(240.)).h(px(32.)).px(px(10.)).rounded(px(8.)).flex().items_center()
        .child(div().pl(px(2.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(crate::theme::Theme::sidebar_section()).child(f.name.clone()))
        .child(div().ml(px(2.)).size(px(18.)).flex().items_center().justify_center().child(icon("chevron-down", 12., crate::theme::Theme::sidebar_chevron())))
        .children(sidebar::mark(f, |_, _, _| {}, |_, _| {}));
    let marks = row()
        .child(item("Synced (no mark)", heading(&folder("m1", "MoonNotes Notes", SyncState::Synced { at: now - 60_000 }))))
        .child(item("Syncing", heading(&folder("m2", "Archive", SyncState::Syncing { phase: Phase::Uploading, done: 3, total: 9, bytes: None }))))
        .child(item("Paused", heading(&folder("m5", "Travel", SyncState::Paused { done: 3, total: 9 }))))
        .child(item("Offline", heading(&folder("m3", "Recipes", SyncState::Offline))))
        .child(item("Needs attention", heading(&folder("m4", "Work", SyncState::Attention(Reason::QuotaFull)))))
        .child(item("Synced, hovered (cloud; the tip says end-to-end encrypted)", heading(&folder("m6", "Diary", SyncState::Synced { at: now - 60_000 })).child(div().flex_1()).child(sidebar::cloud(&folder("m6", "Diary", SyncState::Synced { at: now - 60_000 }), true, 1.))));
    let pop = sidebar::explain(&folder("p", "Work", SyncState::Attention(Reason::QuotaFull)), Some(quota), &on);

    let open = g.is(("sync-fold", 0));
    let fold = cx.listener(|g, _: &(), _, cx| { g.flip(("sync-fold", 0)); cx.notify(); });
    let say = |cx: &mut Cx| { let me = cx.entity().downgrade(); move |k: crate::cloud::Keep, _: &mut Window, cx: &mut App| { let _ = me.update(cx, |g, cx| g.say(format!("{k:?}"), cx)); } };
    let blocks = conflict::Place::Blocks { parent: vec![], start: 2, len: 1, ours: String::new() };
    let bars = div().w(px(640.)).flex().flex_col().gap(px(12.))
        .child(item("A passage changed on both (click “Han’s iPad's version” to expand)", conflict::bar_el("g-bar-1", &bar(blocks.clone(), "Ship the beta on Friday, after the last round of fixes.", 1), open, true, say(cx), move |w, cx| fold(&(), w, cx)).w(px(640.))))
        .child(item("Deleted here, changed on the other device", conflict::bar_el("g-bar-2", &bar(conflict::Place::Blocks { parent: vec![], start: 4, len: 0, ours: String::new() }, "A paragraph rewritten there.", 1), false, true, say(cx), |_, _| {}).w(px(640.))))
        .child(item("Title, icon or cover; one record with 3 places", conflict::bar_el("g-bar-3", &bar(conflict::Place::Head, "Weekly notes", 3), false, true, say(cx), |_, _| {}).w(px(640.))))
        .child(item("A whole file (not a document, or no common base)", conflict::bar_el("g-bar-4", &bar(conflict::Place::Whole, "", 1), false, true, say(cx), |_, _| {}).w(px(640.))))
        .child(item("The other way round: theirs is shown, mine is folded", conflict::bar_el("g-bar-5", &conflict::Bar { reverse: true, ..bar(blocks.clone(), "Ship the beta on Thursday.", 1) }, true, true, say(cx), |_, _| {}).w(px(640.))))
        .child(item("An agent changed the same passage meanwhile (merged on saving)", conflict::bar_el("g-bar-6", &conflict::Bar { outside: true, device: "Claude Code".into(), ..bar(blocks.clone(), "Ship the beta on Friday.", 1) }, false, true, say(cx), |_, _| {}).w(px(640.))));

    // end-to-end encryption's notices, each state of a pairing
    let base = Cloud::sample("synced").e2ee;
    let with = |p: Option<Pairing>, waiting: bool, joins: bool, remind: bool| E2ee { pairing: p, waiting, joins: if joins { vec![fdl_core::remote::cloud::status::E2eeJoin { id: "p1".into(), since: 0 }] } else { vec![] }, remind, ..base.clone() };
    let e2ee_states = [
        ("A new device asks to join (join_requests polled)", with(None, false, true, false)),
        ("Allowed, connecting", with(Some(Pairing::Allowing { digits: None }), false, false, false)),
        ("Compare the four digits", with(Some(Pairing::Allowing { digits: Some("4729".into()) }), false, false, false)),
        ("Pairing not finished", with(Some(Pairing::Stopped("The digits didn’t match, so it stopped. Nothing was shared.".into())), false, false, false)),
        ("This device waiting (asking by itself)", with(Some(Pairing::Asking { digits: None }), true, false, false)),
        ("This device waiting: four digits shown", with(Some(Pairing::Asking { digits: Some("4729".into()) }), true, false, false)),
        ("This device waiting: refused", with(Some(Pairing::Stopped("The other device didn’t allow it.".into())), true, false, false)),
        ("One device left, no system backup: one reminder", with(None, false, false, true)),
        ("Two requests at once: neither can be allowed", E2ee { joins: vec![fdl_core::remote::cloud::status::E2eeJoin { id: "p1".into(), since: 0 }, fdl_core::remote::cloud::status::E2eeJoin { id: "p2".into(), since: 0 }], ..base.clone() }),
        ("Wrong recovery code (this device waiting)", with(Some(Pairing::Stopped("That recovery code isn’t right. Check it and try again.".into())), true, false, false)),
    ];
    let e2ee_alerts = div().w(px(640.)).flex().flex_col().gap(px(12.)).children(e2ee_states.into_iter().map(|(label, e)| item(label, div().w(px(640.)).flex().flex_col().gap(px(8.)).children(e2ee::alerts(&e, &on)))));

    let comps = row()
        .child(item("Progress 0 / 40% / 15%+5% / 100%", div().w(px(240.)).flex().flex_col().gap(px(12.)).child(Progress::new(0.)).child(Progress::new(0.4)).child(Progress::new(0.15).then(0.05)).child(Progress::new(1.))))
        .child(item("Avatar 32 / 40 / no name", div().flex().items_center().gap(px(12.)).child(Avatar::new("Han Meimei")).child(Avatar::new("Hannah").sized(40.)).child(Avatar::new(""))))
        .child(item("Avatar tinted (comments)", div().flex().items_center().gap(px(12.)).children(["Hannah", "Leo", "Claude", "Codex"].map(|n| Avatar::new(n).tinted(n).sized(28.)))))
        .child(item("Spinner 12 / 16 / 22", div().flex().items_center().gap(px(16.)).child(Spinner::new(12.).id("g-sp1")).child(Spinner::new(16.).id("g-sp2")).child(Spinner::new(22.).id("g-sp3").color(color::foreground()))))
        .child(item("StatusDot", div().flex().items_center().gap(px(12.)).child(StatusDot::new()).child(StatusDot::new().size(px(7.))).child(StatusDot::new().color(color::destructive()))))
        .child(item("Notice", Notice::new("Cloud storage is full (2 GB). New changes are kept on this computer only.").title("Work").w(px(360.))
            .action(crate::design::Button::primary("g-notice").sized(crate::design::ButtonSize::Sm).label("Manage storage…").on_click(says(cx, "Manage storage…")))));

    div().flex().flex_col().gap(px(32.))
        .child(group("Live: Settings › Sync (switch its state)", live))
        .child(group("States: a folder's sync states", div().child(rows(states, "g-sync-states"))))
        .child(group("States: every reason that needs attention (a notice at the top, one sentence and a button)", div().w(px(640.)).flex().flex_col().gap(px(12.)).children(page::alerts(&CloudStatus { folders: attention, usage: Some(fdl_core::remote::cloud::api::Usage { current: 1 << 30, history: 0, quota, pending: 0 }), ..Default::default() }, &on))))
        .child(group("States: end-to-end encryption notices (at the top, only when needed)", e2ee_alerts))
        .child(group("End-to-end encryption: the notice with no folders (web waiting / four digits shown / open the app first)", div().w(px(440.)).flex().flex_col().gap(px(12.))
            .children(["e2ee-browser", "e2ee-asking", "e2ee-first"].into_iter().filter_map(|st| e2ee::waiting_note(&Cloud::sample(st).e2ee)))))
        .child(group("End-to-end encryption: the notice over a folder page and a phone's home (waiting to join, 3 encrypted folders locked / a new device asks to join)", div().w(px(640.)).flex().flex_col().gap(px(12.))
            .children(e2ee::home_alerts(&Cloud::sample("e2ee-waiting").e2ee, 3, &on))
            .children(e2ee::home_alerts(&Cloud::sample("e2ee").e2ee, 0, &on))))
        .child(group("End-to-end encryption: the QR code for a phone", div().child(e2ee::qr("moonnotes://pair?p=demo&k=0123456789abcdef"))))
        .child(group("States: sidebar marks", marks))
        .child(group("States: what the yellow dot opens", div().child(pop)))
        .child(group("States: conflict bars", bars))
        .child(group("Status components", comps))
}

