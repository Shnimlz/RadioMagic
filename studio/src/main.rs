#![cfg_attr(windows, windows_subsystem = "windows")]
include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

mod album;
mod input;
mod render;
mod theme;

use album::Album;
use gpui::{
    Animation, AnimationExt as _, App, Bounds, BoxShadow, Context, Entity, ExternalPaths,
    Focusable, FontWeight, Hsla, ObjectFit, SharedString, TitlebarOptions, Window, WindowBounds,
    WindowOptions, bounce, div, ease_in_out, img, linear_color_stop, linear_gradient, point,
    prelude::*, px, relative, rgb, size, uniform_list,
};
use input::{TextInput, bind_input_keys};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};
use theme::{Palette, ThemeId, mix_hsla};

enum ExportEvent {
    Layer(usize, String),
    End(anyhow::Result<PathBuf>),
}

struct StudioView {
    album: Album,
    title_input: Entity<TextInput>,
    id_input: Entity<TextInput>,
    en_input: Entity<TextInput>,
    es_input: Entity<TextInput>,
    search_input: Entity<TextInput>,
    editing_track: Option<(usize, Entity<TextInput>)>,
    theme: ThemeId,
    theme_menu_open: bool,
    status_msg: String,
    status_is_error: bool,
    exporting: bool,
    dialog_open: bool,
    export_done: usize,
    dest: Option<PathBuf>,
}

fn open_path(path: &Path) {
    #[cfg(windows)]
    let bin = "explorer.exe";
    #[cfg(not(windows))]
    let bin = "xdg-open";
    let _ = std::process::Command::new(bin).arg(path).spawn();
}

fn is_valid_id(id: &str) -> bool {
    (2..=24).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphabetic()
        && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn derive_id_from_title(title: &str) -> String {
    let mut out = String::with_capacity(24);
    let mut cap_next = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            if out.is_empty() && !ch.is_ascii_alphabetic() {
                continue;
            }
            if cap_next {
                out.push(ch.to_ascii_uppercase());
                cap_next = false;
            } else {
                out.push(ch);
            }
            if out.len() >= 24 {
                break;
            }
        } else {
            cap_next = true;
        }
    }
    if out.len() < 2 {
        out = "Album01".to_owned();
    }
    out
}

fn truncate_filename(name: &str, max_chars: usize) -> String {
    let count = name.chars().count();
    if count <= max_chars {
        return name.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let prefix: String = name.chars().take(keep).collect();
    format!("{prefix}...")
}

fn card_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: Hsla::from(rgb(0x000000)).opacity(0.32),
        offset: point(px(0.0), px(12.0)),
        blur_radius: px(28.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

fn pill(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> gpui::Div {
    div()
        .px(px(9.0))
        .py(px(3.0))
        .rounded(px(99.0))
        .bg(bg)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text.into())
}

impl StudioView {
    fn new(album: Album, cx: &mut Context<Self>) -> Self {
        let theme = ThemeId::AmayoPrism;
        let p = theme.palette();

        let title_input = cx.new(|cx| TextInput::new(cx, "Midnight Frequency", album.title.clone(), p));
        let id_input = cx.new(|cx| TextInput::new(cx, "Midnight93", album.id.clone(), p));
        let en_input = cx.new(|cx| TextInput::new(cx, "Music for late-night drives", album.en.clone(), p));
        let es_input = cx.new(|cx| TextInput::new(cx, "Musica para conducir de noche", album.es.clone(), p));
        let search_input = cx.new(|cx| TextInput::new(cx, "Filter tracks...", "", p).compact(true));

        // Re-render parent whenever any input changes so live validation & filter stay instant
        for ent in [&title_input, &id_input, &en_input, &es_input, &search_input] {
            cx.observe(ent, |_, _, cx| cx.notify()).detach();
        }

        Self {
            album,
            title_input,
            id_input,
            en_input,
            es_input,
            search_input,
            editing_track: None,
            theme,
            theme_menu_open: false,
            status_msg: "Ready · Local processing".into(),
            status_is_error: false,
            exporting: false,
            dialog_open: false,
            export_done: 0,
            dest: None,
        }
    }

    /// Run a blocking `rfd::FileDialog` on a dedicated OS thread so the GPUI
    /// main event loop never freezes (prevents Wayland/X11 "Application Not Responding").
    fn run_dialog<T, F, OnDone>(&mut self, cx: &mut Context<Self>, work: F, on_done: OnDone)
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
        OnDone: FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    {
        if self.dialog_open || self.exporting {
            return;
        }
        self.dialog_open = true;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                match rx.try_recv() {
                    Ok(val) => {
                        let _ = this.update(cx, |studio, cx| {
                            studio.dialog_open = false;
                            on_done(studio, val, cx);
                            cx.notify();
                        });
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |studio, cx| {
                            studio.dialog_open = false;
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn sync_album_from_inputs(&mut self, cx: &App) {
        self.album.title = self.title_input.read(cx).value().to_owned();
        self.album.id = self.id_input.read(cx).value().to_owned();
        self.album.en = self.en_input.read(cx).value().to_owned();
        self.album.es = self.es_input.read(cx).value().to_owned();
    }

    fn commit_track_edit(&mut self, cx: &mut Context<Self>) {
        if let Some((idx, input)) = self.editing_track.take() {
            let val = input.read(cx).value().trim().to_owned();
            if !val.is_empty() {
                if let Some((_, title)) = self.album.tracks.get_mut(idx) {
                    *title = val;
                }
            }
        }
    }

    fn set_theme(&mut self, theme: ThemeId, cx: &mut Context<Self>) {
        self.theme = theme;
        self.theme_menu_open = false;
        let p = theme.palette();
        for ent in [
            &self.title_input,
            &self.id_input,
            &self.en_input,
            &self.es_input,
            &self.search_input,
        ] {
            ent.update(cx, |inp, cx| {
                inp.set_palette(p);
                cx.notify();
            });
        }
        if let Some((_, ref ent)) = self.editing_track {
            ent.update(cx, |inp, cx| {
                inp.set_palette(p);
                cx.notify();
            });
        }
        cx.notify();
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut added_tracks = 0usize;
        for path in paths {
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
                self.album.cover = path;
                continue;
            }
            if !["flac", "wav", "mp3", "m4a", "ogg", "webm", "opus"].contains(&ext.as_str())
                || self.album.tracks.iter().any(|(p, _)| p == &path)
            {
                continue;
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let title = stem
                .split_once(" - ")
                .filter(|(n, _)| n.parse::<u16>().is_ok())
                .map_or(&*stem, |(_, t)| t)
                .to_owned();
            self.album.tracks.push((path, title));
            added_tracks += 1;
        }
        if added_tracks > 0 {
            self.status_msg = format!("Added {added_tracks} track(s) · {} total", self.album.tracks.len());
            self.status_is_error = false;
        }
        cx.notify();
    }

    fn open_or_save_project(&mut self, save: bool, cx: &mut Context<Self>) {
        self.commit_track_edit(cx);
        self.sync_album_from_inputs(cx);
        if save {
            let album_snapshot = self.album.clone();
            self.run_dialog(
                cx,
                move || {
                    rfd::FileDialog::new()
                        .add_filter("Radio Magic", &["json"])
                        .set_file_name("album.rm.json")
                        .save_file()
                        .map(|path| {
                            serde_json::to_vec_pretty(&album_snapshot)
                                .map_err(anyhow::Error::from)
                                .and_then(|b| fs::write(path, b).map_err(anyhow::Error::from))
                        })
                },
                |this, res, _| {
                    if let Some(result) = res {
                        match result {
                            Ok(()) => {
                                this.status_msg = "Project saved".into();
                                this.status_is_error = false;
                            }
                            Err(e) => {
                                this.status_msg = format!("Save error · {e}");
                                this.status_is_error = true;
                            }
                        }
                    }
                },
            );
        } else {
            self.run_dialog(
                cx,
                || {
                    rfd::FileDialog::new()
                        .add_filter("Radio Magic", &["json"])
                        .pick_file()
                        .map(|path| {
                            fs::read(path)
                                .map_err(anyhow::Error::from)
                                .and_then(|b| serde_json::from_slice::<Album>(&b).map_err(anyhow::Error::from))
                        })
                },
                |this, res, cx| {
                    if let Some(result) = res {
                        match result {
                            Ok(loaded) => {
                                this.album = loaded;
                                this.dest = None;
                                this.editing_track = None;
                                let title = this.album.title.clone();
                                let id = this.album.id.clone();
                                let en = this.album.en.clone();
                                let es = this.album.es.clone();
                                this.title_input.update(cx, |i, cx| i.set_value(title, cx));
                                this.id_input.update(cx, |i, cx| i.set_value(id, cx));
                                this.en_input.update(cx, |i, cx| i.set_value(en, cx));
                                this.es_input.update(cx, |i, cx| i.set_value(es, cx));
                                this.status_msg =
                                    format!("Project loaded · {} tracks", this.album.tracks.len());
                                this.status_is_error = false;
                            }
                            Err(e) => {
                                this.status_msg = format!("Open error · {e}");
                                this.status_is_error = true;
                            }
                        }
                    }
                },
            );
        }
    }

    fn pick_cover_async(&mut self, cx: &mut Context<Self>) {
        self.run_dialog(
            cx,
            || {
                rfd::FileDialog::new()
                    .add_filter("Cover", &["png", "jpg", "jpeg"])
                    .pick_file()
            },
            |this, picked, _| {
                if let Some(path) = picked {
                    this.album.cover = path;
                }
            },
        );
    }

    fn pick_output_async(&mut self, cx: &mut Context<Self>) {
        self.run_dialog(
            cx,
            || rfd::FileDialog::new().pick_folder(),
            |this, picked, _| {
                if let Some(dir) = picked {
                    this.album.output = dir;
                }
            },
        );
    }

    fn pick_tracks_async(&mut self, cx: &mut Context<Self>) {
        self.run_dialog(
            cx,
            || {
                rfd::FileDialog::new()
                    .add_filter(
                        "Audio",
                        &["flac", "wav", "mp3", "ogg", "m4a", "opus", "webm"],
                    )
                    .pick_files()
            },
            |this, picked, cx| {
                if let Some(files) = picked {
                    this.add_paths(files, cx);
                }
            },
        );
    }

    fn start_export(&mut self, cx: &mut Context<Self>) {
        if self.exporting {
            return;
        }
        self.commit_track_edit(cx);
        self.sync_album_from_inputs(cx);
        self.exporting = true;
        self.export_done = 0;
        self.dest = None;
        self.status_msg = "Preparing album...".into();
        self.status_is_error = false;
        cx.notify();

        let (tx, rx) = mpsc::channel();
        let album = self.album.clone();
        std::thread::spawn(move || {
            let res = album.export(|n, s| {
                let _ = tx.send(ExportEvent::Layer(n, s));
            });
            let _ = tx.send(ExportEvent::End(res));
        });

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let mut finished = false;
                let mut latest_layer: Option<(usize, String)> = None;
                let mut final_result: Option<anyhow::Result<PathBuf>> = None;

                loop {
                    match rx.try_recv() {
                        Ok(ExportEvent::Layer(n, s)) => latest_layer = Some((n, s)),
                        Ok(ExportEvent::End(r)) => {
                            final_result = Some(r);
                            finished = true;
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            break;
                        }
                    }
                }

                let ok = this.update(cx, |studio, cx| {
                    if let Some((n, s)) = latest_layer {
                        studio.export_done = n;
                        studio.status_msg = s;
                    }
                    if finished {
                        studio.exporting = false;
                        match final_result {
                            Some(Ok(path)) => {
                                studio.status_msg = "Album ready. Local private draft created.".into();
                                studio.status_is_error = false;
                                studio.dest = Some(path);
                            }
                            Some(Err(e)) => {
                                studio.status_msg = format!("Error · {e:#}");
                                studio.status_is_error = true;
                            }
                            None => {
                                studio.status_msg = "Export interrupted".into();
                                studio.status_is_error = true;
                            }
                        }
                    }
                    cx.notify();
                });

                if finished || ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn missing_items(&self, cx: &App) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if !self.album.cover.is_file() {
            missing.push("cover");
        }
        if self.title_input.read(cx).value().trim().is_empty() {
            missing.push("title");
        }
        if !is_valid_id(self.id_input.read(cx).value()) {
            missing.push("valid ID");
        }
        if self.en_input.read(cx).value().trim().is_empty()
            || self.es_input.read(cx).value().trim().is_empty()
        {
            missing.push("descriptions");
        }
        if self.album.tracks.is_empty() {
            missing.push("tracks");
        }
        missing
    }

    fn render_navbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let exporting = self.exporting;
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .px(px(16.0))
            .py(px(10.0))
            .rounded(px(14.0))
            .bg(p.navbar)
            .shadow(card_shadow())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .size(px(9.0))
                            .rounded_full()
                            .bg(p.start)
                            .with_animation(
                                "brand-pulse",
                                Animation::new(Duration::from_secs(6))
                                    .repeat()
                                    .with_easing(bounce(ease_in_out)),
                                move |el, delta| el.bg(mix_hsla(p.start, p.end, delta)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child("Radio Magic"),
                    )
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.start)
                            .child("Studio"),
                    )
                    .child(pill("B42.23", p.end, p.end.opacity(0.14))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("theme-btn")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(9.0))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .text_color(p.text_secondary)
                            .hover(move |s| s.bg(p.card_hover).text_color(p.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.theme_menu_open = !this.theme_menu_open;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .child(div().size(px(6.0)).rounded_full().bg(p.start))
                                    .child(div().size(px(6.0)).rounded_full().bg(p.middle))
                                    .child(div().size(px(6.0)).rounded_full().bg(p.end)),
                            )
                            .child(self.theme.name()),
                    )
                    .child(
                        div()
                            .id("btn-open")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(9.0))
                            .bg(p.card_raised)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.card_hover))
                            .when(!exporting, |el| {
                                el.on_click(cx.listener(|this, _, _, cx| {
                                    this.open_or_save_project(false, cx);
                                }))
                            })
                            .child("Open"),
                    )
                    .child(
                        div()
                            .id("btn-save")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(9.0))
                            .bg(p.card_raised)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.card_hover))
                            .when(!exporting, |el| {
                                el.on_click(cx.listener(|this, _, _, cx| {
                                    this.open_or_save_project(true, cx);
                                }))
                            })
                            .child("Save Project"),
                    ),
            )
    }

    fn render_left_card(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let title_val = self.title_input.read(cx).value().to_owned();
        let id_val = self.id_input.read(cx).value().to_owned();
        let en_val = self.en_input.read(cx).value().to_owned();
        let es_val = self.es_input.read(cx).value().to_owned();

        let id_valid = is_valid_id(&id_val);
        let id_preview = format!("RMAlbum{id_val}");
        let dest_exists = id_valid && self.album.output.join(&id_preview).exists();
        let has_cover = self.album.cover.is_file();
        let cover_name = self
            .album
            .cover
            .file_name()
            .map(|s| truncate_filename(&s.to_string_lossy(), 24));
        let output_str = self.album.output.display().to_string();
        let exporting = self.exporting;

        div()
            .flex()
            .flex_col()
            .w(px(368.0))
            .flex_shrink_0()
            .p(px(18.0))
            .gap(px(10.0))
            .rounded(px(16.0))
            .bg(p.card)
            .shadow(card_shadow())
            // Section header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child("Album Details"),
                    )
                    .child(if has_cover {
                        pill("Cover ready", p.end, p.end.opacity(0.14))
                    } else {
                        pill("No cover", p.text_muted, p.field)
                    }),
            )
            // Cover picker row
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .id("cover-preview")
                            .size(px(80.0))
                            .flex_shrink_0()
                            .rounded(px(14.0))
                            .overflow_hidden()
                            .bg(p.field)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(!exporting, |el| {
                                el.on_click(cx.listener(|this, _, _, cx| {
                                    this.pick_cover_async(cx);
                                }))
                            })
                            .child(if has_cover {
                                img(self.album.cover.clone())
                                    .size(px(80.0))
                                    .object_fit(ObjectFit::Cover)
                                    .rounded(px(14.0))
                                    .into_any_element()
                            } else {
                                div()
                                    .size(px(62.0))
                                    .rounded_full()
                                    .bg(rgb(0x141620))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .size(px(24.0))
                                            .rounded_full()
                                            .bg(p.start)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(div().size(px(7.0)).rounded_full().bg(p.bg)),
                                    )
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .id("btn-pick-cover")
                                    .w(px(124.0))
                                    .py(px(6.0))
                                    .rounded(px(9.0))
                                    .bg(p.card_raised)
                                    .text_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.card_hover))
                                    .when(!exporting, |el| {
                                        el.on_click(cx.listener(|this, _, _, cx| {
                                            this.pick_cover_async(cx);
                                        }))
                                    })
                                    .child(if has_cover { "Change Cover" } else { "Choose Cover" }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("PNG or JPG · 1:1 center crop"),
                            )
                            .when_some(cover_name, |el, name| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.end)
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .id("clear-cover")
                                                .px(px(5.0))
                                                .py(px(1.0))
                                                .rounded(px(5.0))
                                                .text_size(px(11.5))
                                                .text_color(p.danger)
                                                .bg(p.danger.opacity(0.14))
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(p.danger.opacity(0.28)))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.album.cover.clear();
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                            }),
                    ),
            )
            // Album Title
            .child(self.render_labeled_field(
                "Album Title",
                if title_val.trim().is_empty() {
                    pill("Required", p.text_muted, p.field)
                } else {
                    pill("OK", p.end, p.end.opacity(0.14))
                },
                None,
                self.title_input.clone(),
                p,
            ))
            // Stable ID + Auto button
            .child(self.render_labeled_field(
                "Stable ID",
                if id_val.is_empty() {
                    pill("2-24 chars", p.text_muted, p.field)
                } else if id_valid {
                    pill(id_preview, p.end, p.end.opacity(0.14))
                } else {
                    pill("Letter + 2-24", p.warning, p.warning.opacity(0.16))
                },
                Some(
                    div()
                        .id("btn-auto-id")
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.card_hover).text_color(p.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let generated = derive_id_from_title(this.title_input.read(cx).value());
                            this.id_input.update(cx, |inp, cx| inp.set_value(generated, cx));
                            cx.notify();
                        }))
                        .child("Auto"),
                ),
                self.id_input.clone(),
                p,
            ))
            // English Description
            .child(self.render_labeled_field(
                "English Description",
                if en_val.trim().is_empty() {
                    pill("EN", p.text_muted, p.field)
                } else {
                    pill("EN", p.end, p.end.opacity(0.14))
                },
                None,
                self.en_input.clone(),
                p,
            ))
            // Spanish Description
            .child(self.render_labeled_field(
                "Spanish Description",
                if es_val.trim().is_empty() {
                    pill("ES", p.text_muted, p.field)
                } else {
                    pill("ES", p.end, p.end.opacity(0.14))
                },
                None,
                self.es_input.clone(),
                p,
            ))
            // Output Folder
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .mt(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_secondary)
                                    .child("Output Folder"),
                            )
                            .when(dest_exists, |el| {
                                el.child(pill("Already exists", p.warning, p.warning.opacity(0.16)))
                            }),
                    )
                    .child(
                        div()
                            .id("output-folder-tile")
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(11.0))
                            .py(px(8.0))
                            .rounded(px(10.0))
                            .bg(p.field)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.field_hover))
                            .when(!exporting, |el| {
                                el.on_click(cx.listener(|this, _, _, cx| {
                                    this.pick_output_async(cx);
                                }))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_size(px(11.5))
                                    .text_color(if dest_exists { p.warning } else { p.end })
                                    .child(truncate_filename(&output_str, 34)),
                            )
                            .child(
                                div()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(p.card_raised)
                                    .text_size(px(11.5))
                                    .text_color(p.text_primary)
                                    .child("Browse"),
                            ),
                    ),
            )
    }

    fn render_labeled_field(
        &self,
        label: &'static str,
        badge: gpui::Div,
        extra: Option<gpui::Stateful<gpui::Div>>,
        input: Entity<TextInput>,
        p: Palette,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(badge)
                            .when_some(extra, |el, x| el.child(x)),
                    ),
            )
            .child(input)
    }

    fn render_right_card(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total_tracks = self.album.tracks.len();
        let query = self.search_input.read(cx).value().trim().to_lowercase();
        let filtered: Vec<usize> = self
            .album
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, (_, title))| query.is_empty() || title.to_lowercase().contains(&query))
            .map(|(idx, _)| idx)
            .collect();
        let filtered_len = filtered.len();
        let compact = self.album.compact;
        let exporting = self.exporting;
        let missing = self.missing_items(cx);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .p(px(18.0))
            .gap(px(12.0))
            .rounded(px(16.0))
            .bg(p.card)
            .shadow(card_shadow())
            // Header row
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child("Tracks"),
                            )
                            .child(pill(
                                format!("{total_tracks} CD"),
                                p.start,
                                p.start.opacity(0.16),
                            ))
                            .child(pill(
                                format!("{} OGG", total_tracks * 10),
                                p.end,
                                p.end.opacity(0.14),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(total_tracks > 0, |el| {
                                el.child(div().w(px(170.0)).child(self.search_input.clone()))
                                    .child(
                                        div()
                                            .id("btn-clear-tracks")
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(9.0))
                                            .bg(p.danger.opacity(0.14))
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.danger)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(p.danger.opacity(0.26)))
                                            .when(!exporting, |el| {
                                                el.on_click(cx.listener(|this, _, _, cx| {
                                                    this.album.tracks.clear();
                                                    this.editing_track = None;
                                                    this.status_msg = "Track list cleared".into();
                                                    this.status_is_error = false;
                                                    cx.notify();
                                                }))
                                            })
                                            .child("Clear"),
                                    )
                            })
                            .child(
                                div()
                                    .id("btn-add-tracks")
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(10.0))
                                    .bg(linear_gradient(
                                        90.0,
                                        linear_color_stop(p.start, 0.0),
                                        linear_color_stop(p.middle, 1.0),
                                    ))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.92))
                                    .when(!exporting, |el| {
                                        el.on_click(cx.listener(|this, _, _, cx| {
                                            this.pick_tracks_async(cx);
                                        }))
                                    })
                                    .child("+ Add Tracks"),
                            ),
                    ),
            )
            // Virtualized Track List or Animated Empty Waveform
            .child(
                div()
                    .flex_1()
                    .min_h(px(220.0))
                    .w_full()
                    .rounded(px(14.0))
                    .bg(p.field.opacity(0.75))
                    .p(px(8.0))
                    .overflow_hidden()
                    .child(if total_tracks == 0 {
                        self.render_empty_waveform(p).into_any_element()
                    } else if filtered_len == 0 {
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(p.text_muted)
                            .child("No tracks match your filter.")
                            .into_any_element()
                    } else {
                        let filtered_rc = std::rc::Rc::new(filtered);
                        uniform_list(
                            "tracks-virtual-list",
                            filtered_len,
                            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                                let p = this.theme.palette();
                                let mut rows = Vec::with_capacity(range.len());
                                for vis_idx in range {
                                    let real_idx = filtered_rc[vis_idx];
                                    let (path, title) = &this.album.tracks[real_idx];
                                    let path_clone = path.clone();
                                    let title_str = title.clone();
                                    let is_editing = this
                                        .editing_track
                                        .as_ref()
                                        .is_some_and(|(idx, _)| *idx == real_idx);

                                    let row = div()
                                        .id(("track", real_idx))
                                        .w_full()
                                        .h(px(40.0))
                                        .pb(px(4.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .size_full()
                                                .px(px(10.0))
                                                .rounded(px(9.0))
                                                .bg(p.card_raised)
                                                .hover(move |s| s.bg(p.card_hover))
                                                .child(pill(
                                                    format!("{:03}", real_idx + 1),
                                                    p.end,
                                                    p.end.opacity(0.12),
                                                ))
                                                .child(
                                                    div()
                                                        .id(("play", real_idx))
                                                        .px(px(7.0))
                                                        .py(px(3.0))
                                                        .rounded(px(6.0))
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text_secondary)
                                                        .cursor_pointer()
                                                        .hover(move |s| {
                                                            s.bg(p.start.opacity(0.22))
                                                                .text_color(p.text_primary)
                                                        })
                                                        .on_click(move |_, _, _| {
                                                            if path_clone.is_absolute()
                                                                && path_clone.is_file()
                                                            {
                                                                open_path(&path_clone);
                                                            }
                                                        })
                                                        .child("Play"),
                                                )
                                                .child(if is_editing {
                                                    let edit_ent = this
                                                        .editing_track
                                                        .as_ref()
                                                        .map(|(_, e)| e.clone())
                                                        .unwrap();
                                                    div()
                                                        .flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(div().flex_1().child(edit_ent))
                                                        .child(
                                                            div()
                                                                .id(("done-edit", real_idx))
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .rounded(px(6.0))
                                                                .bg(p.end.opacity(0.18))
                                                                .text_size(px(11.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.end)
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(
                                                                    |this, _, _, cx| {
                                                                        this.commit_track_edit(cx);
                                                                        cx.notify();
                                                                    },
                                                                ))
                                                                .child("Done"),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    div()
                                                        .id(("title", real_idx))
                                                        .flex_1()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .text_size(px(13.0))
                                                        .text_color(p.text_primary)
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(
                                                            move |this, _, window, cx| {
                                                                this.commit_track_edit(cx);
                                                                let pal = this.theme.palette();
                                                                let current = this
                                                                    .album
                                                                    .tracks
                                                                    .get(real_idx)
                                                                    .map(|(_, t)| t.clone())
                                                                    .unwrap_or_default();
                                                                let inp = cx.new(|cx| {
                                                                    TextInput::new(
                                                                        cx,
                                                                        "Track title",
                                                                        current,
                                                                        pal,
                                                                    )
                                                                    .compact(true)
                                                                });
                                                                let fh = inp.read(cx).focus_handle(cx);
                                                                window.focus(&fh, cx);
                                                                this.editing_track =
                                                                    Some((real_idx, inp));
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(title_str)
                                                        .into_any_element()
                                                })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .child(
                                                            div()
                                                                .id(("up", real_idx))
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(6.0))
                                                                .text_size(px(11.0))
                                                                .text_color(p.text_secondary)
                                                                .cursor_pointer()
                                                                .hover(move |s| {
                                                                    s.bg(p.field_hover)
                                                                        .text_color(p.text_primary)
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.commit_track_edit(cx);
                                                                        if real_idx > 0 {
                                                                            this.album.tracks.swap(
                                                                                real_idx,
                                                                                real_idx - 1,
                                                                            );
                                                                            cx.notify();
                                                                        }
                                                                    },
                                                                ))
                                                                .child("Up"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("dn", real_idx))
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(6.0))
                                                                .text_size(px(11.0))
                                                                .text_color(p.text_secondary)
                                                                .cursor_pointer()
                                                                .hover(move |s| {
                                                                    s.bg(p.field_hover)
                                                                        .text_color(p.text_primary)
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.commit_track_edit(cx);
                                                                        if real_idx + 1
                                                                            < this.album.tracks.len()
                                                                        {
                                                                            this.album.tracks.swap(
                                                                                real_idx,
                                                                                real_idx + 1,
                                                                            );
                                                                            cx.notify();
                                                                        }
                                                                    },
                                                                ))
                                                                .child("Dn"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("rm", real_idx))
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(6.0))
                                                                .text_size(px(12.0))
                                                                .text_color(p.danger)
                                                                .cursor_pointer()
                                                                .hover(move |s| {
                                                                    s.bg(p.danger.opacity(0.22))
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.commit_track_edit(cx);
                                                                        if real_idx
                                                                            < this.album.tracks.len()
                                                                        {
                                                                            this.album
                                                                                .tracks
                                                                                .remove(real_idx);
                                                                            cx.notify();
                                                                        }
                                                                    },
                                                                ))
                                                                .child("×"),
                                                        ),
                                                ),
                                        );
                                    rows.push(row);
                                }
                                rows
                            }),
                        )
                        .size_full()
                        .into_any_element()
                    }),
            )
            // Codec profile toggle row
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .p(px(3.0))
                            .rounded(px(10.0))
                            .bg(p.field)
                            .gap(px(3.0))
                            .child(
                                div()
                                    .id("mode-opt")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .when(compact, |el| {
                                        el.bg(linear_gradient(
                                            90.0,
                                            linear_color_stop(p.start, 0.0),
                                            linear_color_stop(p.middle, 1.0),
                                        ))
                                        .text_color(rgb(0xffffff))
                                    })
                                    .when(!compact, |el| {
                                        el.text_color(p.text_secondary)
                                            .hover(move |s| s.text_color(p.text_primary))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.album.compact = true;
                                        cx.notify();
                                    }))
                                    .child("Optimized"),
                            )
                            .child(
                                div()
                                    .id("mode-classic")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .when(!compact, |el| {
                                        el.bg(linear_gradient(
                                            90.0,
                                            linear_color_stop(p.start, 0.0),
                                            linear_color_stop(p.middle, 1.0),
                                        ))
                                        .text_color(rgb(0xffffff))
                                    })
                                    .when(compact, |el| {
                                        el.text_color(p.text_secondary)
                                            .hover(move |s| s.text_color(p.text_primary))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.album.compact = false;
                                        cx.notify();
                                    }))
                                    .child("Classic"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.text_secondary)
                                    .child(if compact {
                                        "5 layers/track · Radio & Far 16 kHz mono, Tape 24 kHz, Stereo 32 kHz."
                                    } else {
                                        "5 layers/track · 48 kHz stereo music, 16 kHz mono Radio & Far."
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("Track order defines CD IDs. Keep numbering when updating packs."),
                            ),
                    ),
            )
            // Missing hint + Generate CTA
            .when(!missing.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.text_muted)
                        .child(format!("Missing: {}", missing.join(" · "))),
                )
            })
            .child(
                div()
                    .id("btn-generate")
                    .w_full()
                    .py(px(12.0))
                    .rounded(px(12.0))
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(p.start, 0.0),
                        linear_color_stop(p.middle, 1.0),
                    ))
                    .text_center()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.92))
                    .when(!exporting, |el| {
                        el.on_click(cx.listener(|this, _, _, cx| {
                            this.start_export(cx);
                        }))
                    })
                    .child(if exporting {
                        "Exporting pack..."
                    } else {
                        "Generate Private Pack"
                    }),
            )
    }

    fn render_empty_waveform(&self, p: Palette) -> impl IntoElement {
        const BARS: usize = 36;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .h(px(64.0))
                    .children((0..BARS).map(|i| {
                        let t = i as f32 / (BARS - 1) as f32;
                        let env = (t * std::f32::consts::PI).sin().powf(0.75);
                        let base = 8.0 + 38.0 * env * ((i as f32 * 0.45).sin().abs() * 0.65 + 0.35);
                        let col = if t < 0.5 {
                            mix_hsla(p.start, p.middle, t * 2.0)
                        } else {
                            mix_hsla(p.middle, p.end, (t - 0.5) * 2.0)
                        };
                        let dur_ms = 900 + (i as u64 % 7) * 180;
                        div()
                            .w(px(3.5))
                            .rounded(px(2.0))
                            .bg(col)
                            .with_animation(
                                ("bar", i),
                                Animation::new(Duration::from_millis(dur_ms))
                                    .repeat()
                                    .with_easing(bounce(ease_in_out)),
                                move |el, delta| {
                                    let h = (base * (0.45 + 0.65 * delta)).clamp(6.0, 56.0);
                                    el.h(px(h))
                                },
                            )
                    })),
            )
            .child(
                div()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_primary)
                    .child("Drag & drop audio files or cover art here"),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child("FLAC · WAV · MP3 · OGG · M4A · OPUS · WEBM · PNG · JPG"),
            )
    }

    fn render_footer(&self, p: Palette, _cx: &mut Context<Self>) -> impl IntoElement {
        let total_layers = (self.album.tracks.len() * 5).max(1) as f32;
        let progress = (self.export_done as f32 / total_layers).clamp(0.0, 1.0);
        let dest = self.dest.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .w_full()
            .px(px(14.0))
            .py(px(9.0))
            .rounded(px(12.0))
            .bg(p.navbar)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().size(px(7.0)).rounded_full().bg(if self.status_is_error {
                                p.danger
                            } else {
                                p.end
                            }))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(if self.status_is_error {
                                        p.danger
                                    } else {
                                        p.text_secondary
                                    })
                                    .child(self.status_msg.clone()),
                            ),
                    )
                    .child(if self.exporting {
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.end)
                            .child(format!("{:.0}%", progress * 100.0))
                            .into_any_element()
                    } else if let Some(path) = dest {
                        div()
                            .id("btn-open-dest")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(7.0))
                            .bg(p.card_raised)
                            .text_size(px(12.0))
                            .text_color(p.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.card_hover))
                            .on_click(move |_, _, _| open_path(&path))
                            .child("Open Folder")
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }),
            )
            .when(self.exporting, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded(px(99.0))
                        .bg(p.field)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(progress.max(0.02)))
                                .rounded(px(99.0))
                                .bg(linear_gradient(
                                    90.0,
                                    linear_color_stop(p.start, 0.0),
                                    linear_color_stop(p.end, 1.0),
                                )),
                        ),
                )
            })
    }

    fn render_theme_popover(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top(px(68.0))
            .right(px(18.0))
            .w(px(210.0))
            .p(px(10.0))
            .rounded(px(14.0))
            .bg(p.overlay)
            .shadow(card_shadow())
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .px(px(8.0))
                    .pb(px(4.0))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_muted)
                    .child("AMAYO PALETTE"),
            )
            .children(ThemeId::ALL.into_iter().map(|tid| {
                let tp = tid.palette();
                let active = tid == self.theme;
                div()
                    .id(("theme", tid as usize))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .when(active, |el| el.bg(tp.start.opacity(0.22)))
                    .hover(move |s| s.bg(p.card_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_theme(tid, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(3.0))
                            .child(div().size(px(7.0)).rounded_full().bg(tp.start))
                            .child(div().size(px(7.0)).rounded_full().bg(tp.middle))
                            .child(div().size(px(7.0)).rounded_full().bg(tp.end)),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if active { rgb(0xffffff).into() } else { p.text_primary })
                            .child(tid.name()),
                    )
            }))
    }
}

impl Render for StudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let ready = self.missing_items(cx).is_empty();

        div()
            .relative()
            .size_full()
            .bg(p.bg)
            .font_family("Space Grotesk")
            .text_color(p.text_primary)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                if !this.exporting {
                    this.add_paths(paths.paths().to_vec(), cx);
                }
            }))
            // Ambient top-left gradient wash
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .w(px(520.0))
                    .h(px(320.0))
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(p.start.opacity(0.14), 0.0),
                        linear_color_stop(p.bg.opacity(0.0), 1.0),
                    )),
            )
            // Ambient bottom-right gradient wash
            .child(
                div()
                    .absolute()
                    .bottom(px(0.0))
                    .right(px(0.0))
                    .w(px(520.0))
                    .h(px(320.0))
                    .bg(linear_gradient(
                        315.0,
                        linear_color_stop(p.end.opacity(0.10), 0.0),
                        linear_color_stop(p.bg.opacity(0.0), 1.0),
                    )),
            )
            // Main column layout
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(16.0))
                    .gap(px(12.0))
                    .child(self.render_navbar(p, cx))
                    // Hero row
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .text_size(px(24.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_primary)
                                            .child("Create Album"),
                                    )
                                    .child(pill("99.4 FM · axAudio DSP", p.end, p.end.opacity(0.13))),
                            )
                            .child(if ready {
                                pill("Ready to export", p.end, p.end.opacity(0.16))
                            } else {
                                pill("100% local processing", p.text_secondary, p.card_raised)
                            }),
                    )
                    // 2-column workspace
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .gap(px(14.0))
                            .child(self.render_left_card(p, cx))
                            .child(self.render_right_card(p, cx)),
                    )
                    .child(self.render_footer(p, cx)),
            )
            .when(self.theme_menu_open, |el| el.child(self.render_theme_popover(p, cx)))
    }
}

fn main() {
    if let Some(path) = std::env::args_os()
        .nth(1)
        .filter(|p| p == "--export")
        .and_then(|_| std::env::args_os().nth(2))
    {
        let result = (|| -> anyhow::Result<()> {
            let a: Album = serde_json::from_slice(&fs::read(path)?)?;
            println!("{}", a.export(|_, _| {})?.display());
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }

    let mut album = Album::default();
    album.compact = true;
    album.output = PathBuf::from(
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default(),
    )
    .join("Zomboid/Workshop");

    if let Some(file) = std::env::args_os().nth(1) {
        if let Ok(bytes) = fs::read(file) {
            if let Ok(loaded) = serde_json::from_slice(&bytes) {
                album = loaded;
            }
        }
    }

    gpui_platform::application().run(move |cx: &mut App| {
        let _ = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(include_bytes!("../space-grotesk.ttf"))]);
        bind_input_keys(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1140.0), px(760.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(940.0), px(680.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("Radio Magic Studio")),
                ..Default::default()
            }),
            app_id: Some("radio-magic-studio".into()),
            ..Default::default()
        };

        let initial_album = album.clone();
        let open_task = cx.open_window(options, move |_window, cx| {
            cx.new(|cx| StudioView::new(initial_album, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(err) = open_task.await {
                let msg = format!("Radio Magic Studio failed to open window: {err:#}\n");
                eprint!("{msg}");
                let _ = fs::write("/tmp/radio-magic-studio.log", msg);
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
