//! Connections: Spotify, YouTube, Gmail and Outlook, with the steps to link each.

use super::common::{chip, header};
use super::{Ctx, Page, Slot};
use crate::connections::ConnectionInfo;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use std::collections::HashMap;
use tauri::Manager;

struct Provider {
    id: &'static str,
    title: &'static str,
    blurb: &'static str,
    key_name: &'static str,
    key_hint: &'static str,
    setup: &'static str,
    secret: Option<(&'static str, &'static str)>,
    connect: &'static str,
    /// No sign-in: the card only points somewhere.
    no_oauth: bool,
}

const PROVIDERS: [Provider; 4] = [
    Provider {
        id: "spotify",
        title: "Spotify",
        blurb: "Show what's playing and control the Spotify app on this PC.",
        key_name: "Spotify app key",
        key_hint: "On Spotify's site this is labeled Client ID — not your username.",
        setup: "1) developer.spotify.com/dashboard → create an app. 2) Paste the callback address above into Redirect URIs. 3) Copy the Client ID. 4) Connect and log in with Spotify.",
        secret: None,
        connect: "Connect — then sign in",
        no_oauth: false,
    },
    Provider {
        id: "youtube",
        title: "YouTube",
        blurb: "No Google Cloud. Paste a public channel link in the YouTube tab.",
        key_name: "",
        key_hint: "",
        setup: "Skip Google Console. Open the YouTube tab and paste a channel address such as youtube.com/@name. The Hub reads the public upload feed only.",
        secret: None,
        connect: "Open YouTube tab",
        no_oauth: true,
    },
    Provider {
        id: "gmail",
        title: "Gmail",
        blurb: "Inbox preview on this PC. No Google Cloud, no Client ID.",
        key_name: "Your Gmail address",
        key_hint: "This IS your email, like name@gmail.com.",
        setup: "1) Gmail → Settings → Forwarding and POP/IMAP → Enable IMAP. 2) Turn on 2-Step Verification. 3) myaccount.google.com/apppasswords → create one named Hub. 4) Paste your address and that 16-character password — not your normal password.",
        secret: Some(("Gmail app password", "16 letters Google shows you. Not your regular password.")),
        connect: "Connect Gmail",
        no_oauth: false,
    },
    Provider {
        id: "outlook",
        title: "Outlook",
        blurb: "Outlook.com / Microsoft 365 inbox preview.",
        key_name: "Microsoft app key",
        key_hint: "In Azure this is Application (client) ID — not your Outlook email.",
        setup: "1) Azure → App registrations → New registration. 2) Platform: Mobile and desktop, paste the callback address. 3) Permission Mail.Read. 4) Copy the Application (client) ID, then Connect.",
        secret: None,
        connect: "Connect — then sign in",
        no_oauth: false,
    },
];

pub struct Connect {
    rows: Vec<ConnectionInfo>,
    redirect: String,
    slot: Slot<Result<(Vec<ConnectionInfo>, String), String>>,
    done: Slot<Result<String, String>>,
    loaded: bool,
    drafts: HashMap<&'static str, (String, String)>,
    busy: Option<&'static str>,
    error: Option<String>,
    info: Option<String>,
}

fn read(app: &tauri::AppHandle) -> Result<(Vec<ConnectionInfo>, String), String> {
    Ok((crate::connections::list_connections(app.state())?, crate::connections::oauth_redirect_uri()))
}

impl Connect {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            redirect: String::new(),
            slot: Slot::new(),
            done: Slot::new(),
            loaded: false,
            drafts: HashMap::new(),
            busy: None,
            error: None,
            info: None,
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(Ok((rows, uri))) = self.slot.take() {
            for r in &rows {
                if let Some(p) = PROVIDERS.iter().find(|p| p.id == r.provider) {
                    let d = self.drafts.entry(p.id).or_default();
                    if d.0.is_empty() {
                        d.0 = r.client_id.clone();
                    }
                }
            }
            self.rows = rows;
            self.redirect = uri;
        }
        if let Some(r) = self.done.take() {
            self.busy = None;
            match r {
                Ok(msg) => {
                    self.info = Some(msg);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
            self.loaded = false;
        }
        if !self.loaded {
            self.loaded = true;
            let app = ctx.app.clone();
            self.slot.load(move || read(&app));
        }
        let a = ctx.area;
        let y = header(ui, a, "Connections", "Gmail needs no Google Cloud — use an App password. Spotify and Outlook use their own sites.");
        ui.begin_scroll("connect", rect(a.left, y, a.right - a.left, a.bottom - y));
        let mut cy = y;

        // The callback address.
        let cb = rect(a.left, cy, a.right - a.left - 8.0, 96.0);
        ui.card(cb, 16.0, false);
        ui.text("Callback address — paste this into each developer site", rect(cb.left + 18.0, cb.top + 12.0, cb.right - cb.left - 36.0, 20.0), 13.0, 700, th::TEXT);
        let field = rect(cb.left + 18.0, cb.top + 40.0, cb.right - cb.left - 36.0 - 90.0, 34.0);
        ui.fill(field, 17.0, th::FIELD);
        ui.text(&self.redirect.clone(), rect(field.left + 12.0, field.top, field.right - field.left - 24.0, 34.0), 12.5, 500, th::SOFT);
        if ui.button(rect(cb.right - 18.0 - 80.0, cb.top + 40.0, 80.0, 34.0), "Copy", Btn::Ghost) {
            let text = self.redirect.clone();
            let owner = crate::native_hub::hwnd().unwrap_or(0);
            std::thread::spawn(move || {
                let _ = crate::shelf::copy_text_now(owner, &text);
            });
            self.info = Some("Callback address copied".into());
        }
        cy = cb.bottom + 10.0;
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(a.left, cy, a.right - a.left, 18.0), 12.0, 600, th::BAD);
            cy += 22.0;
        } else if let Some(i) = self.info.clone() {
            ui.text(&i, rect(a.left, cy, a.right - a.left, 18.0), 12.0, 600, th::GOOD);
            cy += 22.0;
        }

        // The four cards, two per row.
        let gap = 14.0;
        let cw = (a.right - a.left - 8.0 - gap) / 2.0;
        let mut row_h: f32 = 0.0;
        for (i, p) in PROVIDERS.iter().enumerate() {
            let col = (i % 2) as f32;
            if i % 2 == 0 && i > 0 {
                cy += row_h + gap;
                row_h = 0.0;
            }
            let x = a.left + col * (cw + gap);
            let inner = cw - 36.0;
            let setup_h = ui.gfx.wrapped_height(p.setup, 11.5, 500, inner);
            let mut h = 18.0 + 26.0 + 22.0 + setup_h + 14.0;
            if !p.no_oauth {
                h += 22.0 + 36.0 + 20.0 + if p.secret.is_some() { 22.0 + 36.0 + 20.0 } else { 0.0 } + 50.0;
            } else {
                h += 50.0;
            }
            let card = rect(x, cy, cw, h);
            row_h = row_h.max(h);
            ui.card(card, 18.0, false);
            let (cx, mut yy) = (x + 18.0, cy + 16.0);
            ui.text(p.title, rect(cx, yy, inner - 120.0, 24.0), 17.0, 700, th::TEXT);
            let row = self.rows.iter().find(|r| r.provider == p.id).cloned();
            let connected = row.as_ref().is_some_and(|r| r.connected);
            let (label, c) = if p.no_oauth { ("NO CLOUD", th::MUTED) } else if connected { ("CONNECTED", th::GOOD) } else { ("NOT LINKED", th::MUTED) };
            let w = ui.width(label, 10.5, 700) + 16.0;
            chip(ui, card.right - 18.0 - w, yy + 2.0, label, c);
            yy += 26.0;
            ui.text(p.blurb, rect(cx, yy, inner, 20.0), 12.5, 500, th::SOFT);
            yy += 22.0;
            ui.para(p.setup, cx, yy, inner, 11.5, 500, th::MUTED);
            yy += setup_h + 14.0;
            if p.no_oauth {
                if ui.button(rect(cx, yy, 160.0, 36.0), p.connect, Btn::Ghost) {
                    ctx.goto = Some(Page::YouTube);
                }
                continue;
            }
            if let Some(acct) = row.as_ref().and_then(|r| r.account_label.clone()) {
                ui.text(&format!("Signed in as: {acct}"), rect(cx + 200.0, card.bottom - 46.0, inner - 200.0, 36.0), 11.5, 500, th::MUTED);
            }
            let draft = self.drafts.entry(p.id).or_default();
            ui.text(p.key_name, rect(cx, yy, inner, 20.0), 12.0, 600, th::SOFT);
            yy += 22.0;
            let ph = if p.id == "gmail" { "name@gmail.com" } else { "Paste the long key from the developer site" };
            ui.field(&format!("key-{}", p.id), rect(cx, yy, inner, 36.0), &mut draft.0, ph);
            yy += 38.0;
            ui.text(p.key_hint, rect(cx, yy, inner, 18.0), 11.0, 500, th::MUTED);
            yy += 20.0;
            if let Some((name, hint)) = p.secret {
                ui.text(name, rect(cx, yy, inner, 20.0), 12.0, 600, th::SOFT);
                yy += 22.0;
                let ph = if row.as_ref().is_some_and(|r| r.has_secret) { "Already saved — paste a new one only to replace" } else { hint };
                ui.secret(&format!("secret-{}", p.id), rect(cx, yy, inner, 36.0), &mut draft.1, ph);
                yy += 38.0;
                ui.text(hint, rect(cx, yy, inner, 18.0), 11.0, 500, th::MUTED);
                yy += 20.0;
            }
            let (id, secret) = (draft.0.trim().to_string(), draft.1.trim().to_string());
            let by = card.bottom - 50.0;
            if ui.button(rect(cx, by, 84.0, 36.0), "Save", Btn::Ghost) {
                let (app, prov) = (ctx.app.clone(), p.id);
                let msg = if prov == "gmail" { "Saved Gmail login".to_string() } else { format!("Saved {prov} app key") };
                self.done.load(move || crate::connections::save_connection_credentials(app.state(), prov.into(), id, secret).map(|_| msg));
                continue;
            }
            if connected {
                if ui.button(rect(cx + 92.0, by, 110.0, 36.0), "Disconnect", Btn::Danger) {
                    let (app, prov) = (ctx.app.clone(), p.id);
                    self.done.load(move || crate::connections::disconnect_provider(app.state(), prov.into()).map(|_| format!("{prov} disconnected")));
                }
            } else {
                let label = if self.busy == Some(p.id) { "Connecting…" } else { p.connect };
                let bw = ui.width(label, 13.0, 600) + 34.0;
                if ui.button(rect(cx + 92.0, by, bw, 36.0), label, Btn::Primary) && self.busy.is_none() && !id.is_empty() {
                    self.busy = Some(p.id);
                    self.error = None;
                    self.info = Some(if p.id == "gmail" { "Checking Gmail with your app password…".into() } else { format!("Browser opening for {} — sign in there.", p.id) });
                    let (app, prov) = (ctx.app.clone(), p.id);
                    self.done.load(move || {
                        crate::connections::save_connection_credentials(app.state(), prov.into(), id, secret)?;
                        tauri::async_runtime::block_on(crate::connections::connect_provider(app.clone(), app.state(), prov.into()))?;
                        Ok(format!("{prov} connected"))
                    });
                }
            }
        }
        cy += row_h + 20.0;
        ui.end_scroll("connect", cy - y);
    }
}
