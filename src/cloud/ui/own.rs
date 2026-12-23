//! Settings › Sync with a server of one's own: 「MoonNotes Account / own
//! Services er” at the top; picked and none connected, on a computer one button, Deploy to Cloudflare (the page
//! MoonNotes fills in opens, the token copied there is taken off the clipboard, a domain asked for only in
//! mainland China, then its steps), with Connect to a server you have (a link pasted) a link away; connected, the server — its address, version, storage, region, space — with
//! Add a device (a one-time link and its QR code), Change Key, Upgrade Services er and Disconnect, then the folders as
//! with an account. Drawn from a [`CloudStatus`] alone (the text boxes come from the window).

use super::*;
use crate::design::{Button, ButtonSize, Card, Item, Notice, Progress, Segment, Segmented, Separator, Spinner, alpha, color, geo, icon};
use crate::settings::group;
use super::page::phone_like;
use gpui::prelude::FluentBuilder;

/// This computer's text boxes (`Workspace::own_inputs`); None in the component gallery panel and where there is no
/// keyboard to type a token with.
pub struct Inputs { pub connect: AnyElement, pub token: AnyElement, pub domain: AnyElement, pub connect_open: bool, pub domain_open: bool }

/// Connecting to or deploying a server of one's own is under way or asked for, none connected yet.
pub fn choosing(s: &CloudStatus) -> bool {
    // (MoonNotes) no service of its own: a server of the person's own is the only kind there is to set up
    if s.server.is_none() && !fdl_core::remote::cloud::local::has_official() { return true }
    // A link offered from outside is asked about whichever server this is.
    matches!(s.setup, Some(Setup::Offer { .. })) || s.server.is_none() && matches!(s.setup, Some(Setup::Choose | Setup::Token { .. } | Setup::Address { .. } | Setup::Connecting | Setup::Deploying { .. } | Setup::Failed { .. }))
}

/// What a paste that is neither a connection link nor a server's address gets.
pub fn not_a_link() -> &'static str {
    tr("That doesn’t look like a server’s connection link, which looks like https://quiet-sync.yourname.workers.dev/pair#qk_…. Get one with Settings › Sync › Add Device on a device that’s connected.")
}

/// What the connection link is and where it comes from, said wherever one is asked for.
fn what_link_is() -> &'static str {
    if crate::cloud::web_client() { tr("Paste the server’s connection link, which looks like https://….workers.dev/pair#qk_…. Choose Settings › Sync › Add Device on a device that’s connected to get one; MoonNotes also showed it when the server was deployed. The server’s address alone works too: paste it and you’re told what’s next. This browser then syncs straight with your server, not through MoonNotes; deploy a server from the MoonNotes app or the command line.") }
    else if phone_like() { tr("On a computer that’s connected, open Settings › Sync, choose Add Device and scan its QR code with the Camera. Or paste the connection link (https://…/pair#…) here; the server’s address alone works too, and you’re told what’s next.") }
    else { tr("Paste the server’s connection link, which looks like https://….workers.dev/pair#qk_…. MoonNotes showed it when the server was deployed; Settings › Sync › Add Device on a device that’s connected gives a new one. The server’s address alone works too: paste it and you’re told what’s next.") }
}

/// A server's address with no key (pasted alone, or the one this device lost its connection to): what the
/// key is, and the two ways to it — Add a device on a device that's connected (its link pasted in `connect`), or,
/// with none, a new key made with the Cloudflare account it runs on (a computer's app; one click when it
/// kept the token it deployed with: `cloudflare`).
pub fn address_card(base: &str, cloudflare: bool, on: &OnAct, connect: Option<AnyElement>, busy: bool, cancel: bool) -> Card {
    let g = geo();
    let head = |t: &'static str| div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(t);
    let deploys = !phone_like() && !crate::cloud::web_client();
    let section = || div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(8.));
    Card::new("sync-own-address").w_full()
        .child(section().pt(px(16.))
            .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(crate::localized_format!("{}’s key is missing", host(base))))
            .child(muted(tr("That’s the server’s address. Connecting also takes the server’s key, which comes in a link like https://…/pair#qk_… (the key is what follows the #). Two ways to get one:"))))
        .child(Separator::new())
        .child(section()
            .child(head(tr("A device that’s connected")))
            .child(muted(if crate::cloud::phones_shown() { tr("On it, open Settings › Sync and choose Add Device, then paste the link it shows here; on a phone, scan its QR code with the Camera.") } else { tr("On it, open Settings › Sync and choose Add Device, then paste the link it shows here.") }))
            .when_some(connect, |d, c| d.child(div().w_full().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().child(c))
                .child(Button::primary("sync-own-connect").sized(ButtonSize::Sm).label(tr("Connect")).disabled(busy).on_click(send(on, Act::Connect))))))
        .child(Separator::new())
        .child(section()
            .child(head(tr("No device connected")))
            .child(muted(if deploys { tr("Make a new key with the Cloudflare account the server runs on; this computer connects with it and shows the new connection link. The old key and links stop working; devices already connected stay connected.") }
                else { tr("In MoonNotes on a computer, paste this address and choose Find with Cloudflare; once it’s connected, choose Add Device there to connect this one.") }))
            .when(deploys, |d| d.child(div().flex().items_center().gap(px(8.))
                .child(Button::outline("sync-own-recover").sized(ButtonSize::Sm).label(if cloudflare { tr("Find with the Saved Cloudflare Access") } else { tr("Find with Cloudflare…") }).disabled(busy).on_click(send(on, Act::Recover(base.to_string()))))
                .when(cancel, |d| d.child(Button::ghost("sync-own-address-cancel").sized(ButtonSize::Sm).label(tr("Cancel")).on_click(send(on, Act::DismissSetup)))))))
}

/// Servers of one's own this device was connected to and isn't now, each with Reconnect.
fn known_group(s: &CloudStatus, on: &OnAct) -> Option<AnyElement> {
    if s.known.is_empty() { return None }
    let rows = s.known.iter().take(3).enumerate().map(|(i, b)| div().w_full().child(Item::new(host(b))
        .description(Some(tr("This device was connected to it before.").to_string()))
        .child(Button::outline(("sync-own-reconnect", i)).sized(ButtonSize::Sm).label(tr("Reconnect")).on_click(send(on, Act::Reconnect(b.clone()))))).into_any_element()).collect();
    Some(group("sync-own-known", Some(tr("Servers connected before")), rows).into_any_element())
}

/// A link from outside, asked about: “Connect to <host>？」 and Connect.
pub fn offer(link: &str, on: &OnAct) -> Option<Notice> {
    let c = fdl_core::remote::cloud::local::Connection::parse(link)?;
    Some(Notice::new(tr("Only connect to a server you deployed yourself or got from someone you trust. Once connected, you choose which folders sync with it."))
        .title(crate::localized_format!("Connect to {}?", host(&c.base)))
        .action(Button::primary("sync-own-offer-connect").sized(ButtonSize::Sm).label(tr("Connect")).on_click(send(on, Act::ConnectTo(link.to_string()))))
        .action(Button::outline("sync-own-offer-cancel").sized(ButtonSize::Sm).label(tr("Cancel")).on_click(send(on, Act::DismissSetup))))
}

/// Whether the page shows 「MoonNotes Account / Your own server”: signed out, or on (or setting up) a server of one's own.
/// The web client holds one at a time (its copies and session are this browser's): only before connecting.
/// Without [`crate::cloud::selfhost_entries`] only while on one already (to go back to MoonNotes's).
pub fn shows_chooser(s: &CloudStatus) -> bool {
    let on = crate::cloud::selfhost_entries();
    if crate::cloud::web_client() { return on && s.server.is_none() && (choosing(s) || matches!(s.account, AccountState::SignedOut | AccountState::SigningIn)) }
    s.server.is_some() || on && (choosing(s) || matches!(s.account, AccountState::SignedOut | AccountState::SigningIn))
}

/// 「MoonNotes Account / Your own server”.
pub fn chooser(s: &CloudStatus, on: &OnAct) -> Div {
    let own = s.server.is_some() || choosing(s);
    let official = fdl_core::remote::cloud::local::has_official();
    div().w_full().flex().justify_center().child(Segmented::new("sync-server")
        .when(official, |g| g.child(Segment::new(("sync-server", 0usize), tr("MoonNotes account")).selected(!own).on_click(send(on, Act::UseOfficial))))
        .child(Segment::new(("sync-server", 1usize), tr("Your own server")).selected(own).on_click(send(on, Act::UseOwn))))
}

fn text_sm(s: impl Into<SharedString>) -> Div { div().text_size(px(geo().text)).line_height(px(geo().text * 1.5)).child(crate::ui::ui_para(s.into())) }
fn muted(s: impl Into<SharedString>) -> Div { text_sm(s).text_color(color::muted_foreground()) }

/// A deploy's step as the person reads it.
pub fn step_text(i: usize) -> &'static str {
    match i {
        0 => tr("Checking your Cloudflare account…"),
        1 => tr("Making the database…"),
        2 => tr("Setting up storage…"),
        3 => tr("Uploading the server…"),
        4 => tr("Giving it an address…"),
        _ => tr("Waiting for it to start…"),
    }
}

/// None connected. A computer's app: one card, Deploy to Cloudflare, with already there Services er? opening the box for a
/// link; once Cloudflare's token page is open, what to do there (the token is taken off the clipboard
/// when MoonNotes comes back to the front: [`watch`]), a domain only where it's needed, then the deploy's
/// progress. A phone and the web client connect only (Cloudflare's API takes no calls from them).
pub fn setup(s: &CloudStatus, on: &OnAct, inputs: Option<Inputs>) -> Div {
    let g = geo();
    let busy = matches!(s.setup, Some(Setup::Connecting | Setup::Deploying { .. }));
    let (connect, token, domain, connect_open, domain_open) = inputs.map_or((None, None, None, false, false), |i| (Some(i.connect), Some(i.token), Some(i.domain), i.connect_open, i.domain_open));
    let failure = match &s.setup { Some(Setup::Failed { message }) => Some(Notice::new(message.clone()).title(tr("That didn’t work")).action(Button::outline("sync-own-dismiss").sized(ButtonSize::Sm).label(tr("OK")).on_click(send(on, Act::DismissSetup)))), _ => None };
    let offered = match &s.setup { Some(Setup::Offer { link }) => offer(link, on), _ => None };
    let deploys = !phone_like() && !crate::cloud::web_client();
    // an address with no key: where the key comes from, the box for a link in it
    if let Some(Setup::Address { base, cloudflare }) = &s.setup { return div().w_full().flex().flex_col().gap(px(g.section_gap)).children(offered).children(failure).child(address_card(base, *cloudflare, on, connect, busy, true)) }
    let connect_row = div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(10.))
        .child(muted(what_link_is()))
        .child(div().w_full().flex().items_center().gap(px(8.))
            .children(connect.map(|c| div().flex_1().min_w_0().child(c)))
            .child(Button::primary("sync-own-connect").sized(ButtonSize::Sm).label(tr("Connect")).disabled(busy)
                .when(matches!(s.setup, Some(Setup::Connecting)), |b| b.label(tr("Connecting…")))
                .on_click(send(on, Act::Connect))));
    let connect_group = group("sync-own-connect-group", Some(tr("Connect to a server you have")), vec![connect_row.into_any_element()]);
    let title = |t: &'static str| div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(t);
    let body = div().w_full().flex().flex_col().gap(px(g.section_gap)).children(offered).children(failure);
    let body = body.children(known_group(s, on));
    if !deploys {
        let intro = Card::new("sync-own-intro").w_full().items_center().px(px(32.)).py(px(24.)).gap(px(8.))
            .child(title(tr("Sync through a server of your own")))
            .child(muted(tr("The server is in your own Cloudflare account, and your files only pass through it.")).max_w(px(440.)).text_center());
        return body.child(intro).child(connect_group);
    }
    match s.setup {
        Some(Setup::Deploying { step, of }) => body.child(Card::new("sync-own-deploying").w_full().px(px(g.item_px)).py(px(20.)).gap(px(12.))
            .child(title(tr("Deploying to Cloudflare")))
            .child(div().flex().items_center().gap(px(8.)).child(Spinner::new(14.).id("sync-own-deploy-spin")).child(text_sm(step_text(step)).text_color(color::foreground())))
            .child(Progress::new((step as f32 + 0.5) / of.max(1) as f32).id("sync-own-deploy-progress"))
            .child(muted(tr("About a minute; this computer is connected when it’s done.")).text_size(px(g.text_xs)))),
        Some(Setup::Token { china, ref recover }) => {
            let finding = recover.is_some();
            let wants_domain = !finding && (china || domain_open);
            let card = Card::new("sync-own-token").w_full().px(px(g.item_px)).py(px(20.)).gap(px(12.))
                .child(div().flex().items_center().gap(px(8.)).child(Spinner::new(14.).id("sync-own-token-spin")).child(title(tr("Waiting for you to copy the token…"))))
                .child(muted(if finding { tr("On the Cloudflare page that opened, make sure you’re signed in to the account the server runs on, then choose Continue, Create Token and Copy. Finding it starts on its own when you come back to MoonNotes.") } else { tr("On the Cloudflare page that opened, choose Continue, then Create Token, then Copy. Deploying starts on its own when you come back to MoonNotes. No Cloudflare account yet? Sign up for free first.") }))
                .when(wants_domain, |c| c
                    .child(muted(if china { tr("It looks like you’re in mainland China, where workers.dev addresses can’t be reached. First enter an address on a domain you have in Cloudflare (like sync.example.com), then copy the token.") } else { tr("The server takes this address; its domain must be in your Cloudflare account.") }))
                    .children(domain))
                .when(!wants_domain && !finding, |c| c.child(div().child(Button::link("sync-own-show-domain").sized(ButtonSize::Sm).label(tr("Use a domain of your own…")).on_click(send(on, Act::ShowDomain)))))
                .child(Separator::new())
                .child(muted(tr("Didn’t start on its own? Paste the token here:")).text_size(px(g.text_xs)))
                .child(div().w_full().flex().items_center().gap(px(8.))
                    .children(token.map(|t| div().flex_1().min_w_0().child(t)))
                    .child(Button::primary("sync-own-deploy").sized(ButtonSize::Sm).label(if finding { tr("Find@@recover") } else { tr("Deploy") }).on_click(send(on, Act::Deploy))))
                .child(div().flex().items_center().gap(px(8.))
                    .child(Button::outline("sync-own-token-page").sized(ButtonSize::Sm).icon("globe").label(tr("Open Cloudflare Again")).on_click(send(on, Act::OpenTokenPage)))
                    .child(Button::outline("sync-own-token-cancel").sized(ButtonSize::Sm).label(tr("Cancel")).on_click(send(on, Act::DismissSetup))));
            body.child(card)
        }
        _ => {
            let start = Card::new("sync-own-intro").w_full().items_center().px(px(32.)).py(px(28.)).gap(px(10.))
                .child(div().size(px(48.)).rounded_full().bg(color::muted()).flex().items_center().justify_center().child(icon("cloud", 22., color::foreground())))
                .child(div().pt(px(4.)).child(title(tr("Sync through a server of your own"))))
                .child(muted(tr("Deploy to your own Cloudflare account in about a minute. The free plan is enough, there’s no MoonNotes account, and your files only pass through your account.")).max_w(px(440.)).text_center())
                .child(div().pt(px(6.)).child(Button::primary("sync-own-start").label(tr("Deploy to Cloudflare")).disabled(busy).on_click(send(on, Act::StartDeploy))))
                .when(!connect_open && !matches!(s.setup, Some(Setup::Connecting)), |c| c.child(Button::link("sync-own-show-connect").sized(ButtonSize::Sm).label(tr("Have a server? Connect to it")).on_click(send(on, Act::ShowConnect))));
            body.child(start).when(connect_open || matches!(s.setup, Some(Setup::Connecting)), |b| b.child(connect_group))
        }
    }
}

/// What the server is called here: its host (and port, for a local one).
pub fn host(base: &str) -> String { fdl_core::remote::cloud::local::host(base).replace('_', ":") }

/// The server connected to: where it is, what it runs, its space, then Add a device / Change Key / Upgrade Services er.
pub fn server_card(s: &CloudStatus, srv: &OwnServer, on: &OnAct) -> Card {
    let g = geo();
    let info = srv.info.as_ref();
    let storage = info.map(|i| if i.storage == "r2" { "R2" } else { "Durable Objects" });
    let region = info.map(|i| region_name(&i.region));
    let desc = [info.map(|i| crate::localized_format!("Version {}", i.version)), storage.map(String::from), region].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let app = env!("CARGO_PKG_VERSION");
    #[cfg(not(target_family = "wasm"))]
    let older = info.is_some_and(|i| fdl_core::remote::cloud::deploy::older(&i.version, app));
    #[cfg(target_family = "wasm")]
    let older = false;
    let mut card = Card::new("sync-own-server").w_full()
        .child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().items_center().gap(px(12.))
            .child(div().size(px(40.)).flex_none().rounded_full().bg(color::muted()).flex().items_center().justify_center().child(icon("cloud", 18., color::foreground())))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).truncate().child(host(&srv.base)))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.5)).text_color(color::muted_foreground()).truncate().child(if desc.is_empty() { tr("Your own server").to_string() } else { desc }))));
    if info.is_some_and(|i| i.key != "set") {
        card = card.child(Separator::new()).child(div().px(px(g.item_px)).py(px(g.item_py)).child(Notice::new(tr("The server has no key set (MOONNOTES_KEY), so new devices can’t connect. Choose Change Key here to make one.")).plain()));
    }
    if let Some(u) = &s.usage {
        let q = u.quota.max(1) as f32;
        card = card.child(Separator::new()).child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(10.))
            .child(div().flex().items_baseline().justify_between().gap(px(12.))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).text_color(color::foreground()).child(tr("Storage@@space")))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.5)).text_color(color::muted_foreground()).child(crate::localized_format!("{} of {} used", size(u.current + u.history), size(u.quota)))))
            .child(Progress::new(u.current as f32 / q).then(u.history as f32 / q))
            .child(div().text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::muted_foreground()).child(tr("The limit stays within Cloudflare’s free plan with room to spare; past the free allowance, Cloudflare bills your account or pauses the service."))));
    }
    card = card.child(Separator::new()).child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_wrap().gap(px(8.))
        .when(crate::cloud::selfhost_entries(), |d| d.child(Button::primary("sync-own-pair").sized(ButtonSize::Sm).icon("plus").label(tr("Add Device")).on_click(send(on, Act::PairDevice))))
        .child(Button::outline("sync-own-rotate").sized(ButtonSize::Sm).label(tr("Change Key…")).on_click(send(on, Act::RotateKey)))
        .when(older && !phone_like(), |d| d.child(Button::outline("sync-own-upgrade").sized(ButtonSize::Sm).label(crate::localized_format!("Upgrade to {}", app)).on_click(send(on, Act::UpgradeServer)))));
    if let Some(Setup::Link { link, app_link, expires, key }) = &s.setup { card = card.child(Separator::new()).child(link_row(link, app_link, *expires, *key, on)) }
    card
}

/// Just deployed, or a key made again with Cloudflare: the link to keep, said plainly — it is the server's
/// key, the other devices connect with it — with Copy Link and save as File…; Add a device can always make another.
pub fn keep_notice(link: &str, app_link: &str, on: &OnAct) -> Card {
    let g = geo();
    let (copy, save, done) = (link.to_string(), link.to_string(), on.clone());
    Card::new("sync-own-keep").w_full().child(div().w_full().px(px(g.item_px)).py(px(16.)).flex().gap(px(16.))
        .when(crate::cloud::phones_shown(), |d| d.child(qr(app_link, 3.)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(8.))
            .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(tr("Keep this connection link")))
            .child(muted(if crate::cloud::phones_shown() { tr("It’s the server’s key: phones, other computers and the web app connect to this server with it. Keep it in a password manager, or save it to a file somewhere safe, and don’t share it. A device that’s connected can always make a one-time link with Add Device.") }
                else { tr("It’s the server’s key: other computers and the web app connect to this server with it. Keep it in a password manager, or save it to a file somewhere safe, and don’t share it. A device that’s connected can always make a one-time link with Add Device.") }))
            .child(div().w_full().px(px(8.)).py(px(6.)).rounded(px(6.)).bg(color::muted()).text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::foreground()).font_family(crate::theme::MONO_FONT).child(link.to_string()))
            .child(div().flex().flex_wrap().gap(px(8.))
                .child(Button::primary("sync-own-keep-copy").sized(ButtonSize::Sm).icon("copy").label(tr("Copy Link")).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                .when(!phone_like() && !crate::cloud::web_client(), |d| d.child(Button::outline("sync-own-keep-save").sized(ButtonSize::Sm).label(tr("Save to a File…")).on_click(send(on, Act::SaveLink(save.clone())))))
                .child(Button::ghost("sync-own-keep-done").sized(ButtonSize::Sm).label(tr("I’ve Kept It")).on_click(move |_, w, cx| done(Act::DismissSetup, w, cx))))))
}

/// The text save as File… writes: what the link is, how to use it, the link.
pub fn link_file(link: &str, base: &str) -> String {
    if !crate::cloud::phones_shown() {
        return crate::localized_format!("MoonNotes sync server connection link\n\nServer: {}\nConnection link (the server’s key; don’t share it):\n{}\n\nTo connect another device: in MoonNotes, open Settings › Sync › Your own server, paste the link above and choose Connect.\n", host(base), link)
    }
    crate::localized_format!("MoonNotes sync server connection link\n\nServer: {}\nConnection link (the server’s key; don’t share it):\n{}\n\nTo connect another device: in MoonNotes, open Settings › Sync › Your own server, paste the link above and choose Connect.\nOn a phone: scan the QR code Add Device shows on a connected computer, or paste this link.\n", host(base), link)
}

/// A link to add a device with: its QR code (a phone's camera opens MoonNotes with it), the link to copy,
/// how long it works.
fn link_row(link: &str, app_link: &str, expires: Option<u64>, key: bool, on: &OnAct) -> AnyElement {
    let g = geo();
    let title = if key { tr("The new key") } else { tr("Add a device") };
    let text = if key { tr("The old connection link no longer works; devices already connected stay connected. This link is shown only now: keep it in a password manager if you need it.").to_string() } else {
        let until = expires.map(|e| crate::ui::format_time(e / 1000)).unwrap_or_default();
        if crate::cloud::phones_shown() { crate::localized_format!("On iPhone or iPad, scan this code with the Camera and choose Open in MoonNotes; on a computer, paste the link in Settings › Sync › Your own server. It works once, until {}.", until) }
        else { crate::localized_format!("On another computer, paste the link in Settings › Sync › Your own server. It works once, until {}.", until) }
    };
    let (copy, done) = (link.to_string(), on.clone());
    div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().gap(px(16.))
        .when(crate::cloud::phones_shown(), |d| d.child(qr(app_link, 4.)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(8.))
            .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(title))
            .child(muted(text))
            .child(div().w_full().px(px(8.)).py(px(6.)).rounded(px(6.)).bg(color::muted()).text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::foreground()).font_family(crate::theme::MONO_FONT).child(link.to_string()))
            .child(div().flex().gap(px(8.))
                .child(Button::outline("sync-own-copy").sized(ButtonSize::Sm).icon("copy").label(tr("Copy Link")).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                .child(Button::ghost("sync-own-link-done").sized(ButtonSize::Sm).label(tr("Done")).on_click(move |_, w, cx| done(Act::DismissSetup, w, cx)))))
        .into_any_element()
}

/// `text`'s QR code, `m` points a module, on white with a margin of two (cameras read it in the dark look too).
pub fn qr(text: &str, m: f32) -> Div {
    let rows = fdl_core::remote::cloud::local::qr(text);
    let n = rows.len() as f32;
    div().flex_none().p(px(2. * m)).bg(gpui::white()).rounded(px(6.)).border_1().border_color(alpha(color::foreground(), 0.1)).size(px((n + 4.) * m + 2.))
        .child(div().size(px(n * m)).flex().flex_col().children(rows.into_iter().map(|r| div().h(px(m)).flex().children(r.into_iter().map(|on| div().size(px(m)).when(on, |d| d.bg(gpui::black())))))))
}

/// A Durable Objects region's name.
pub fn region_name(r: &str) -> String {
    match r {
        "enam" => tr("Eastern North America"), "wnam" => tr("Western North America"), "sam" => tr("South America"),
        "weur" => tr("Western Europe"), "eeur" => tr("Eastern Europe"), "apac" => tr("Asia-Pacific"), "oc" => tr("Oceania"),
        "afr" => tr("Africa"), "me" => tr("Middle East"), _ => tr("Automatic"),
    }.to_string()
}

/// Connected before, the session gone (signed out here, or this device removed on another): the address and connecting again.
pub fn disconnected(srv: &OwnServer, s: &CloudStatus, on: &OnAct, inputs: Option<Inputs>) -> Div {
    let g = geo();
    let c = Card::new("sync-own-gone").w_full().child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).child(
        Notice::new(crate::localized_format!("This device is no longer connected to {} (it may have been removed on another device, or the server’s key was changed). Your folders are all still here and sync again once it’s connected.", host(&srv.base))).plain()));
    let page = div().w_full().flex().flex_col().gap(px(geo().section_gap)).child(c);
    // nothing under way: where this server's key comes from, as for an address pasted alone
    if matches!(s.setup, None | Some(Setup::Choose)) || matches!(&s.setup, Some(Setup::Address { base, .. }) if *base == srv.base) {
        let connect = inputs.map(|i| i.connect);
        return page.child(address_card(&srv.base, srv.cloudflare, on, connect, false, false));
    }
    page.child(setup(&CloudStatus { setup: s.setup.clone(), known: s.known.clone(), ..Default::default() }, on, inputs))
}

/// Disconnect in place of Sign out and Delete account: a server of one's own has no account to delete.
pub fn footer(on: &OnAct) -> Div {
    let row = Item::new(tr("Disconnect").to_string())
        .description(Some(if crate::cloud::web_client() { tr("This browser stops syncing with the server, and its copies and session here are cleared; your folders stay on the server. The server and other devices are unaffected.") } else if phone_like() { tr("This device stops syncing with the server; its files stay. The server and other devices are unaffected.") } else { tr("This computer stops syncing with the server; its files stay. The server and other devices are unaffected; to remove the server, delete its Worker in Cloudflare.") }.to_string()))
        .child(Button::outline("sync-own-disconnect").sized(ButtonSize::Sm).label(tr("Disconnect")).on_click(send(on, Act::SignOut)));
    group("sync-own-footer", None, vec![div().w_full().child(row).into_any_element()])
}

// ---- the text boxes (one set for the app: a page drawn again keeps what was typed)

/// Which box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input { Connect, Token, Domain }

struct Boxes { connect: Entity<crate::input::TextField>, token: Entity<crate::input::TextField>, domain: Entity<crate::input::TextField>, _subs: Vec<Subscription> }
impl Global for Boxes {}

impl Boxes {
    fn of(&self, i: Input) -> &Entity<crate::input::TextField> { match i { Input::Connect => &self.connect, Input::Token => &self.token, Input::Domain => &self.domain } }
}

/// What's typed in box `i` (empty before the page made them).
pub fn text(i: Input, cx: &App) -> String { cx.try_global::<Boxes>().map(|b| b.of(i).read(cx).text.clone()).unwrap_or_default() }

/// Empties box `i` (the token once used: it waits in the keychain, not on the page).
pub fn clear(i: Input, cx: &mut App) { if let Some(e) = cx.try_global::<Boxes>().map(|b| b.of(i).clone()) { e.update(cx, |f, cx| f.set_text("", cx)) } }

/// The boxes, made the first time; ↩ in one connects or deploys.
pub fn inputs(cx: &mut Context<Workspace>) -> Inputs {
    if !cx.has_global::<Boxes>() {
        let field = |placeholder: &'static str, mono: bool, cx: &mut Context<Workspace>| cx.new(|cx| { let mut f = crate::input::TextField::new(placeholder, cx); f.placeholder_color = color::muted_foreground(); f.mono = mono; f });
        let connect = field(tr("https://…/pair#…"), true, cx);
        let token = field(tr("Cloudflare API token"), true, cx);
        let domain = field(tr("sync.example.com"), false, cx);
        let submit = |act: Act| move |_: &mut Workspace, _: Entity<crate::input::TextField>, ev: &crate::input::TextFieldEvent, cx: &mut Context<Workspace>| {
            if *ev != crate::input::TextFieldEvent::Submit { return }
            match act {
                Act::Connect => { let t = text(Input::Connect, cx); if !t.trim().is_empty() { Cloud::connect(&t, cx) } }
                _ => {
                    let (t, d) = (text(Input::Token, cx), text(Input::Domain, cx));
                    if t.trim().is_empty() { return }
                    match Cloud::status(cx).setup.clone() { Some(Setup::Token { recover: Some(base), .. }) => Cloud::recover(Some(&t), &base, cx), _ => Cloud::deploy(&t, Some(d.trim().to_string()).filter(|d| !d.is_empty()), cx) }
                    clear(Input::Token, cx)
                }
            }
        };
        let subs = vec![cx.subscribe(&connect, submit(Act::Connect)), cx.subscribe(&token, submit(Act::Deploy)), cx.subscribe(&domain, submit(Act::Deploy))];
        cx.set_global(Boxes { connect, token, domain, _subs: subs });
    }
    let b = cx.global::<Boxes>();
    let boxed = |id: &'static str, e: &Entity<crate::input::TextField>| crate::design::Field::new(id).w_full().child(div().flex_1().min_w_0().flex().child(e.clone())).into_any_element();
    let f = cx.try_global::<Flow>().cloned().unwrap_or_default();
    Inputs { connect: boxed("sync-own-connect-field", &b.connect), token: boxed("sync-own-token-field", &b.token), domain: boxed("sync-own-domain-field", &b.domain), connect_open: f.connect_open, domain_open: f.domain_open }
}

// ---- what's open on the page, and the token taken off the clipboard

/// already there Services er? and Use your own domain… opened; the last clipboard text tried as a token (not tried twice).
#[derive(Clone, Default)]
pub struct Flow { pub connect_open: bool, pub domain_open: bool, tried: String }
impl Global for Flow {}

/// Opens the connect box or the domain box.
pub fn open(i: Input, cx: &mut App) {
    let mut f = cx.try_global::<Flow>().cloned().unwrap_or_default();
    match i { Input::Connect => f.connect_open = true, Input::Domain => f.domain_open = true, Input::Token => {} }
    cx.set_global(f)
}

/// The clipboard's text, once, when MoonNotes comes back to the front while Cloudflare's token page is out:
/// a token there deploys (where a domain is wanted and none is typed yet, it waits in the token box).
/// Stops when the setup moves on. Polls the active window, so nothing in the app's own focus handling changes.
#[cfg(not(target_family = "wasm"))]
pub fn watch(cx: &mut App) {
    // a phone pastes the token in the field: iOS asks Allow Paste for every read the person didn't start
    if cfg!(mobile) { return }
    cx.spawn(async move |cx| {
        let mut front = true;
        loop {
            cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            let go = cx.update(|cx| {
                let Some(Setup::Token { china, recover }) = Cloud::status(cx).setup.clone() else { return false };
                let now = cx.active_window().is_some();
                let back = now && !front;
                front = now;
                if !back { return true }
                let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) else { return true };
                let clip = clip.trim().to_string();
                let mut f = cx.try_global::<Flow>().cloned().unwrap_or_default();
                if !fdl_core::remote::cloud::deploy::looks_like_token(&clip) || f.tried == clip { return true }
                f.tried = clip.clone();
                // with Cloudflare Recover: no domain to wait for
                if let Some(base) = recover { cx.set_global(f); Cloud::recover(Some(&clip), &base, cx); clear(Input::Token, cx); return false }
                let wants_domain = china || f.domain_open;
                cx.set_global(f);
                let domain = text(Input::Domain, cx).trim().to_string();
                if wants_domain && domain.is_empty() {
                    if let Some(e) = cx.try_global::<Boxes>().map(|b| b.token.clone()) { e.update(cx, |t, cx| t.set_text(&clip, cx)) }
                    return true
                }
                Cloud::deploy(&clip, Some(domain).filter(|d| !d.is_empty()), cx);
                clear(Input::Token, cx);
                false
            });
            if !go { break }
        }
    }).detach()
}
