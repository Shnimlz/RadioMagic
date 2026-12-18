use crate::{
    StudioView,
    album::{self, ExistingPack, PackKind, UpgradeReport, Visibility},
    card_shadow,
    download::{
        self, DownloadEvent, DownloadMode, DownloadOutcome, DownloadRequest, Format, Inspection,
        LARGE_PLAYLIST_WARN_THRESHOLD, LONG_TRACK_WARN_SECS, MAX_ALBUM_TRACKS, ProgressStage,
        SourcePlan,
    },
    open_path, pill,
    settings::Language,
    theme::{Palette, ThemeId},
    truncate_filename,
};
use gpui::{
    Context, Div, FontWeight, SharedString, Stateful, div, linear_color_stop, linear_gradient,
    prelude::*, px, relative,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Editor,
    Tour(usize),
    Settings,
    Download,
    Visibility,
    Upgrade,
}

#[derive(Default)]
pub enum UpgradePhase {
    #[default]
    Idle,
    Inspecting,
    Running {
        done: usize,
        total: usize,
        current: String,
    },
}

#[derive(Default)]
pub struct UpgradeState {
    pub path: Option<std::path::PathBuf>,
    pub pack: Option<ExistingPack>,
    pub target_visibility: Option<Visibility>,
    pub phase: UpgradePhase,
    pub report: Option<UpgradeReport>,
}

impl UpgradeState {
    #[must_use]
    pub fn is_busy(&self) -> bool {
        !matches!(self.phase, UpgradePhase::Idle)
    }
}

pub struct DownloadPreview {
    pub inspection: Inspection,
    pub mode: DownloadMode,
    pub limit: usize,
    pub cached_count: usize,
}

pub struct DownloadProgress {
    pub completed: usize,
    pub total: usize,
    pub current_title: String,
    pub stage: ProgressStage,
    pub reused: usize,
    pub failed: usize,
}

#[derive(Default)]
pub enum DownloadPhase {
    #[default]
    Idle,
    Inspecting {
        cancel: Arc<AtomicBool>,
    },
    Running {
        cancel: Arc<AtomicBool>,
        progress: DownloadProgress,
    },
}

#[derive(Default)]
pub struct DownloadState {
    pub phase: DownloadPhase,
    pub preview: Option<DownloadPreview>,
    pub last_outcome: Option<DownloadOutcome>,
}

impl DownloadState {
    #[must_use]
    pub fn is_busy(&self) -> bool {
        !matches!(self.phase, DownloadPhase::Idle)
    }
}

pub fn button(
    id: &'static str,
    text: impl Into<SharedString>,
    p: Palette,
    active: bool,
) -> Stateful<Div> {
    button_id(id, text, p, active)
}

fn button_id(
    id: impl Into<gpui::ElementId>,
    text: impl Into<SharedString>,
    p: Palette,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .cursor_pointer()
        .rounded(px(9.))
        .px(px(13.))
        .py(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(if active { p.end } else { p.card_raised })
        .text_color(if active { p.bg } else { p.text_primary })
        .hover(move |s| s.bg(if active { p.start } else { p.card_hover }))
        .child(text.into())
}

fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

fn heading(text: &'static str) -> Div {
    div()
        .font_family("Syne")
        .font_weight(FontWeight::BOLD)
        .text_size(px(30.))
        .child(text)
}

fn label(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .min_w_0()
        .text_size(px(13.))
        .text_color(p.text_secondary)
        .child(text.into())
}

impl Visibility {
    pub fn label(self, l: Language) -> &'static str {
        match self {
            Self::Private => l.pick(
                "Private draft created locally",
                "Borrador privado creado localmente",
                "Rascunho privado criado localmente",
            ),
            Self::Public => l.pick(
                "Public draft created locally · not uploaded",
                "Borrador público local · sin subir",
                "Rascunho público local · sem envio",
            ),
        }
    }
}

fn stage_label(stage: ProgressStage, l: Language) -> &'static str {
    match stage {
        ProgressStage::Downloading => l.pick("Downloading…", "Descargando…", "Baixando…"),
        ProgressStage::Converting => l.pick("Converting…", "Convirtiendo…", "Convertendo…"),
        ProgressStage::Splitting => l.pick(
            "Splitting chapter…",
            "Dividiendo capítulo…",
            "Dividindo capítulo…",
        ),
        ProgressStage::Waiting => l.pick(
            "Pacing requests…",
            "Pausa anti-límite…",
            "Pausa entre requisições…",
        ),
        ProgressStage::Reusing => l.pick(
            "Reusing from disk…",
            "Reutilizando del disco…",
            "Reutilizando do disco…",
        ),
    }
}

impl StudioView {
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.exporting || self.dialog_open || self.download.is_busy() || self.upgrade.is_busy() {
            return;
        }
        self.commit_track_edit(cx);
        self.panel_error = None;
        self.page = page;
        if page == Page::Download {
            self.refresh_download_preview();
        } else if page == Page::Visibility {
            self.sync_album_from_inputs(cx);
            let dest = self.album.output.join(format!("RMAlbum{}", self.album.id));
            self.existing_summary = album::read_workshop_summary(&dest);
            self.keep_workshop_text = self.existing_summary.is_some();
        }
        cx.notify();
    }

    pub fn save_settings(&mut self) {
        self.panel_error = self.settings.save().err().map(|e| {
            let message = self.settings.language.pick(
                "Cannot save settings",
                "No se pueden guardar los ajustes",
                "Erro ao salvar configurações",
            );
            format!("{message} · {e}")
        });
    }

    fn remaining_album_slots(&self) -> usize {
        MAX_ALBUM_TRACKS.saturating_sub(self.album.tracks.len())
    }

    fn refresh_download_preview(&mut self) {
        let remaining = self.remaining_album_slots();
        let format = self.format;
        let base_dest = self.settings.download_dir();
        if let Some(prev) = self.download.preview.as_mut() {
            let max_items = prev
                .inspection
                .total_items_for_mode(prev.mode)
                .min(remaining);
            if max_items == 0 {
                prev.limit = 0;
            } else if prev.limit == 0 || prev.limit > max_items {
                prev.limit = max_items;
            }
            prev.cached_count = base_dest.as_deref().map_or(0, |dest| {
                download::count_cached_tracks(&prev.inspection, prev.mode, prev.limit, format, dest)
            });
        }
    }

    fn set_download_mode(&mut self, mode: DownloadMode, cx: &mut Context<Self>) {
        let remaining = self.remaining_album_slots();
        if let Some(prev) = self.download.preview.as_mut() {
            prev.mode = mode;
            prev.limit = prev.inspection.default_limit(mode, remaining);
        }
        self.download.last_outcome = None;
        self.refresh_download_preview();
        cx.notify();
    }

    fn set_download_limit(&mut self, limit: usize, cx: &mut Context<Self>) {
        let remaining = self.remaining_album_slots();
        if let Some(prev) = self.download.preview.as_mut() {
            let max_items = prev
                .inspection
                .total_items_for_mode(prev.mode)
                .min(remaining);
            prev.limit = limit.min(max_items);
        }
        self.download.last_outcome = None;
        self.refresh_download_preview();
        cx.notify();
    }

    fn languages(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        row().children(Language::ALL.into_iter().map(|lang| {
            let name = lang.pick("English", "Español", "Português");
            button(name, name, p, self.settings.language == lang).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.settings.language = lang;
                    for (field, hint) in [
                        (&this.title_input, lang.title_hint()),
                        (&this.en_input, lang.english_hint()),
                        (&this.es_input, lang.spanish_hint()),
                        (&this.search_input, lang.filter()),
                    ] {
                        field.update(cx, |input, cx| {
                            input.set_placeholder(hint);
                            cx.notify();
                        });
                    }
                    this.status_msg = lang
                        .pick("Ready to edit", "Listo para editar", "Pronto para editar")
                        .into();
                    this.status_is_error = false;
                    this.save_settings();
                    cx.notify();
                },
            ))
        }))
    }

    fn back(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        button(
            "back",
            self.settings.language.pick("Back", "Volver", "Voltar"),
            p,
            false,
        )
        .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Editor, cx)))
    }

    fn settings_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let game = self.locations.game.clone();
        let game_path = game.as_ref().map_or_else(
            || {
                l.pick(
                    "Game not found",
                    "Juego no detectado",
                    "Jogo não encontrado",
                )
                .to_owned()
            },
            |path| path.display().to_string(),
        );
        let workshop = self.locations.workshop.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(heading(l.pick("Settings", "Ajustes", "Configurações")))
                    .child(self.back(p, cx)),
            )
            .child(
                row()
                    .justify_between()
                    .child(label(
                        l.pick(
                            "Interface language",
                            "Idioma de la interfaz",
                            "Idioma da interface",
                        ),
                        p,
                    ))
                    .child(self.languages(p, cx)),
            )
            .child(label(l.pick("Theme", "Tema", "Tema"), p))
            .child(
                row()
                    .flex_wrap()
                    .children(ThemeId::ALL.into_iter().map(|theme| {
                        let tp = theme.palette();
                        let selected = theme == self.settings.theme;
                        row()
                            .id(theme.name())
                            .w(px(142.))
                            .px(px(9.))
                            .py(px(8.))
                            .rounded(px(9.))
                            .cursor_pointer()
                            .bg(p.field)
                            .border_1()
                            .border_color(if selected { tp.end } else { p.field })
                            .hover(move |s| s.bg(p.card_hover))
                            .child(div().size(px(14.)).rounded_full().bg(linear_gradient(
                                45.,
                                linear_color_stop(tp.start, 0.),
                                linear_color_stop(tp.end, 1.),
                            )))
                            .child(div().text_size(px(12.)).child(theme.name()))
                            .on_click(cx.listener(move |this, _, _, cx| this.set_theme(theme, cx)))
                    })),
            )
            .child(
                row()
                    .justify_between()
                    .child(label(format!("Steam · {game_path}"), p))
                    .when_some(game, |el, path| {
                        el.child(
                            button("game", l.pick("Open", "Abrir", "Abrir"), p, false)
                                .on_click(move |_, _, _| open_path(&path)),
                        )
                    }),
            )
            .when_some(workshop, |el, path| {
                el.child(
                    row()
                        .justify_between()
                        .child(label(format!("Workshop · {}", path.display()), p))
                        .child(
                            button(
                                "restore",
                                l.pick(
                                    "Use for this album",
                                    "Usar para este álbum",
                                    "Usar neste álbum",
                                ),
                                p,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.album.output = path.clone();
                                    this.dest = None;
                                    this.navigate(Page::Editor, cx);
                                },
                            )),
                        ),
                )
            })
            .child(self.download_folder(p, cx))
            .child(
                row().child(
                    button(
                        "guide",
                        l.pick(
                            "Replay quick guide",
                            "Repetir guía rápida",
                            "Rever guia rápido",
                        ),
                        p,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Tour(0), cx))),
                ),
            )
    }

    fn download_folder(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let dir = self.settings.download_dir();
        let path = dir
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        row()
            .justify_between()
            .child(label(
                format!("{} · {path}", l.pick("Downloads", "Descargas", "Downloads")),
                p,
            ))
            .child(
                button(
                    "change-downloads",
                    l.pick("Change folder", "Cambiar carpeta", "Trocar pasta"),
                    p,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let dir = dir.clone();
                    this.run_dialog(
                        cx,
                        move || {
                            let mut dialog = rfd::FileDialog::new();
                            if let Some(d) = dir.filter(|d| d.is_dir()) {
                                dialog = dialog.set_directory(d);
                            }
                            dialog.pick_folder()
                        },
                        |this, dir, _| {
                            if let Some(dir) = dir {
                                this.settings.downloads = Some(dir);
                                this.save_settings();
                                this.refresh_download_preview();
                            }
                        },
                    );
                })),
            )
    }

    fn begin_inspect(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open || self.exporting || self.download.is_busy() {
            return;
        }
        let l = self.settings.language;
        let url = self.url_input.read(cx).value().trim().to_owned();
        if url.is_empty() {
            self.panel_error = Some(
                l.pick(
                    "Enter an HTTP or HTTPS link",
                    "Introduce un enlace HTTP o HTTPS",
                    "Insira um link HTTP ou HTTPS",
                )
                .into(),
            );
            cx.notify();
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let cache = self.tool_cache.clone();
        self.download.phase = DownloadPhase::Inspecting { cancel };
        self.download.preview = None;
        self.download.last_outcome = None;
        self.panel_error = None;
        cx.notify();

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = download::inspect(&url, &cache, &worker_cancel, l);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                match rx.try_recv() {
                    Ok(result) => {
                        let _ = this.update(cx, |studio, cx| {
                            let cancelled = match &studio.download.phase {
                                DownloadPhase::Inspecting { cancel } => {
                                    cancel.load(Ordering::Relaxed)
                                }
                                _ => false,
                            };
                            studio.download.phase = DownloadPhase::Idle;
                            match result {
                                Ok(inspection) if !cancelled => {
                                    let mode = inspection.default_mode();
                                    let remaining = studio.remaining_album_slots();
                                    let limit = inspection.default_limit(mode, remaining);
                                    let cached_count =
                                        studio.settings.download_dir().as_deref().map_or(0, |d| {
                                            download::count_cached_tracks(
                                                &inspection,
                                                mode,
                                                limit,
                                                studio.format,
                                                d,
                                            )
                                        });
                                    studio.download.preview = Some(DownloadPreview {
                                        inspection,
                                        mode,
                                        limit,
                                        cached_count,
                                    });
                                }
                                Err(e) if !cancelled => {
                                    studio.panel_error = Some(format!("{e:#}"));
                                }
                                _ => {}
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |studio, cx| {
                            studio.download.phase = DownloadPhase::Idle;
                            studio.panel_error = Some(
                                l.pick(
                                    "Link inspection interrupted",
                                    "Análisis de enlace interrumpido",
                                    "Análise do link interrompida",
                                )
                                .into(),
                            );
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn begin_download(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open || self.exporting || self.download.is_busy() {
            return;
        }
        let l = self.settings.language;
        let Some(dest) = self.settings.download_dir() else {
            self.panel_error = Some(
                l.pick("Choose a folder", "Elige una carpeta", "Escolha uma pasta")
                    .into(),
            );
            cx.notify();
            return;
        };
        let remaining = self.remaining_album_slots();
        if remaining == 0 {
            self.panel_error = Some(
                l.pick(
                    "Album already has the maximum of 999 tracks",
                    "El álbum ya alcanzó el máximo de 999 pistas",
                    "O álbum já atingiu o limite máximo de 999 faixas",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let Some(preview) = self.download.preview.as_ref() else {
            self.begin_inspect(cx);
            return;
        };
        let total = preview
            .limit
            .min(preview.inspection.total_items_for_mode(preview.mode))
            .min(remaining);
        if total == 0 {
            return;
        }

        let req = DownloadRequest {
            inspection: preview.inspection.clone(),
            mode: preview.mode,
            limit: total,
            format: self.format,
            dest,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let cache = self.tool_cache.clone();

        self.download.phase = DownloadPhase::Running {
            cancel,
            progress: DownloadProgress {
                completed: 0,
                total,
                current_title: String::new(),
                stage: ProgressStage::Downloading,
                reused: 0,
                failed: 0,
            },
        };
        self.download.last_outcome = None;
        self.panel_error = None;
        cx.notify();

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            download::execute(&req, &cache, &worker_cancel, l, |ev| {
                let _ = tx.send(ev);
            });
        });

        cx.spawn(async move |this, cx| {
            let mut single_title: Option<String> = None;
            let mut inserted_tracks = 0usize;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let mut latest_progress: Option<DownloadProgress> = None;
                let mut ready_tracks: Vec<(std::path::PathBuf, String)> = Vec::new();
                let mut final_outcome: Option<DownloadOutcome> = None;
                let mut disconnected = false;

                loop {
                    match rx.try_recv() {
                        Ok(DownloadEvent::Progress {
                            completed,
                            total,
                            current_title,
                            stage,
                            reused,
                            failed,
                        }) => {
                            latest_progress = Some(DownloadProgress {
                                completed,
                                total,
                                current_title,
                                stage,
                                reused,
                                failed,
                            });
                        }
                        Ok(DownloadEvent::TrackReady { path, title }) => {
                            ready_tracks.push((path, title));
                        }
                        Ok(DownloadEvent::Finished(outcome)) => {
                            final_outcome = Some(outcome);
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }

                let ok = this.update(cx, |studio, cx| {
                    for (path, title) in ready_tracks {
                        if single_title.is_none() {
                            single_title = Some(title.clone());
                        }
                        if studio.add_downloaded_track(path, title) {
                            inserted_tracks += 1;
                        }
                    }
                    if let Some(prog) = latest_progress
                        && let DownloadPhase::Running { progress, .. } = &mut studio.download.phase
                    {
                        *progress = prog;
                    }

                    if let Some(outcome) = final_outcome.take() {
                        studio.download.phase = DownloadPhase::Idle;
                        let clean = !outcome.cancelled
                            && outcome.failures.is_empty()
                            && outcome.stopped_early_reason.is_none()
                            && outcome.fatal_error.is_none();

                        if clean && outcome.added > 0 {
                            studio.status_msg = if outcome.added == 1 {
                                let title = single_title.take().unwrap_or_default();
                                format!(
                                    "{} · {title}",
                                    l.pick("Added", "Pista añadida", "Faixa adicionada")
                                )
                            } else if outcome.reused > 0 {
                                format!(
                                    "{} {} · {} {}",
                                    l.pick("Added", "Añadidas", "Adicionadas"),
                                    outcome.added,
                                    outcome.reused,
                                    l.pick("reused", "reutilizadas", "reutilizadas"),
                                )
                            } else {
                                format!(
                                    "{} {} {}",
                                    l.pick("Added", "Añadidas", "Adicionadas"),
                                    outcome.added,
                                    l.pick("tracks", "pistas", "faixas"),
                                )
                            };
                            studio.status_is_error = false;
                            studio.download.preview = None;
                            studio.download.last_outcome = None;
                            studio.url_input.update(cx, |i, cx| i.set_value("", cx));
                            studio.search_input.update(cx, |i, cx| i.set_value("", cx));
                            studio.navigate(Page::Editor, cx);
                        } else if let Some(err) = outcome.fatal_error.clone()
                            && outcome.added == 0
                            && !outcome.cancelled
                        {
                            studio.panel_error = Some(err);
                            studio.refresh_download_preview();
                        } else {
                            if inserted_tracks > 0 {
                                studio.status_msg = format!(
                                    "+{inserted_tracks} · {} total",
                                    studio.album.tracks.len()
                                );
                                studio.status_is_error = false;
                            }
                            studio.download.last_outcome = Some(outcome);
                            studio.refresh_download_preview();
                        }
                    } else if disconnected {
                        studio.download.phase = DownloadPhase::Idle;
                        studio.panel_error = Some(
                            l.pick(
                                "Download interrupted",
                                "Descarga interrumpida",
                                "Download interrompido",
                            )
                            .into(),
                        );
                        studio.refresh_download_preview();
                    }
                    cx.notify();
                });

                if disconnected || ok.is_err() {
                    break;
                }
                let still_running = this
                    .read_with(cx, |studio, _| {
                        matches!(studio.download.phase, DownloadPhase::Running { .. })
                    })
                    .unwrap_or(false);
                if !still_running {
                    break;
                }
            }
        })
        .detach();
    }

    fn render_download_preview(
        &self,
        preview: &DownloadPreview,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let l = self.settings.language;
        let remaining = self.remaining_album_slots();
        let total_for_mode = preview.inspection.total_items_for_mode(preview.mode);
        let effective_max = total_for_mode.min(remaining);
        let selected_count = preview.limit.min(effective_max);

        let (title, type_badge, extra_badge, cap_badge, duration_badge) =
            match &preview.inspection.plan {
                SourcePlan::Single { entry, chapters } => {
                    let kind = if chapters.len() >= 2 {
                        format!(
                            "{} · {} {}",
                            l.pick("Mix", "Mix", "Mix"),
                            chapters.len(),
                            l.pick("chapters", "capítulos", "capítulos")
                        )
                    } else {
                        l.pick("Single track", "Una pista", "Faixa única")
                            .to_owned()
                    };
                    let dur = entry.duration_secs.map(download::format_duration);
                    (entry.title.clone(), kind, None, None, dur)
                }
                SourcePlan::Collection {
                    title,
                    is_dynamic_mix,
                    truncated_at_cap,
                    entries,
                    unavailable_count,
                    ..
                } => {
                    let kind = if *is_dynamic_mix {
                        format!(
                            "YouTube Mix · {} {}",
                            entries.len(),
                            l.pick("loaded", "cargadas", "carregadas")
                        )
                    } else {
                        format!(
                            "Playlist · {} {}",
                            entries.len(),
                            l.pick("tracks", "pistas", "faixas")
                        )
                    };
                    let unavail = (*unavailable_count > 0).then(|| {
                        format!(
                            "{unavailable_count} {}",
                            l.pick("unavailable", "no disponibles", "indisponíveis")
                        )
                    });
                    let cap = (*truncated_at_cap).then(|| {
                        if *is_dynamic_mix {
                            l.pick("Capped at 250", "Tope 250", "Limite 250")
                        } else {
                            l.pick("Capped at 999", "Tope 999", "Limite 999")
                        }
                    });
                    (title.clone(), kind, unavail, cap, None)
                }
            };

        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.field);

        // Header + badges
        let mut badges = row()
            .flex_wrap()
            .child(pill(type_badge, p.end, p.end.opacity(0.14)));
        if let Some(dur) = duration_badge {
            badges = badges.child(pill(dur, p.start, p.start.opacity(0.16)));
        }
        if let Some(unavail) = extra_badge {
            badges = badges.child(pill(unavail, p.text_muted, p.card_raised));
        }
        if let Some(cap) = cap_badge {
            badges = badges.child(pill(cap, p.warning, p.warning.opacity(0.16)));
        }

        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_primary)
                        .child(truncate_filename(&title, 76)),
                )
                .child(badges),
        );

        // Mode switcher (Single with chapters OR Collection with single_video_url)
        match &preview.inspection.plan {
            SourcePlan::Single { chapters, .. } if chapters.len() >= 2 => {
                let ch_count = chapters.len();
                card = card.child(
                    row()
                        .flex_wrap()
                        .child(
                            button(
                                "mode-chapters",
                                format!(
                                    "{} ({ch_count})",
                                    l.pick(
                                        "Split by chapters",
                                        "Dividir por capítulos",
                                        "Dividir por capítulos"
                                    )
                                ),
                                p,
                                preview.mode == DownloadMode::SplitChapters,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_download_mode(DownloadMode::SplitChapters, cx);
                            })),
                        )
                        .child(
                            button(
                                "mode-whole",
                                l.pick(
                                    "Whole track (1)",
                                    "Pista completa (1)",
                                    "Faixa inteira (1)",
                                ),
                                p,
                                preview.mode == DownloadMode::SingleWhole,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_download_mode(DownloadMode::SingleWhole, cx);
                            })),
                        ),
                );
            }
            SourcePlan::Collection {
                is_dynamic_mix,
                entries,
                single_video_url: Some(_),
                ..
            } => {
                let col_label = if *is_dynamic_mix {
                    format!(
                        "{} ({})",
                        l.pick("Mix queue", "Cola del Mix", "Fila do Mix"),
                        entries.len()
                    )
                } else {
                    format!(
                        "{} ({})",
                        l.pick("Full playlist", "Playlist entera", "Playlist inteira"),
                        entries.len()
                    )
                };
                card = card.child(
                    row()
                        .flex_wrap()
                        .child(
                            button(
                                "mode-collection",
                                col_label,
                                p,
                                preview.mode == DownloadMode::Collection,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_download_mode(DownloadMode::Collection, cx);
                            })),
                        )
                        .child(
                            button(
                                "mode-single-item",
                                l.pick("Only this track", "Solo esta pista", "Só esta faixa"),
                                p,
                                preview.mode == DownloadMode::SingleWhole,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_download_mode(DownloadMode::SingleWhole, cx);
                            })),
                        ),
                );
            }
            _ => {}
        }

        // Limit presets for multi-track modes
        if effective_max > 1 {
            let mut presets: Vec<usize> = [10, 25, 50, 100, 250]
                .into_iter()
                .filter(|&n| n < effective_max)
                .collect();
            presets.push(effective_max);

            card = card.child(
                row()
                    .flex_wrap()
                    .child(label(l.pick("Limit:", "Límite:", "Limite:"), p))
                    .children(presets.into_iter().map(|n| {
                        let is_all = n == effective_max;
                        let text = if is_all {
                            format!("{} ({n})", l.pick("All", "Todas", "Todas"))
                        } else {
                            n.to_string()
                        };
                        button_id(("limit", n), text, p, selected_count == n).on_click(
                            cx.listener(move |this, _, _, cx| this.set_download_limit(n, cx)),
                        )
                    })),
            );
        }

        if effective_max < total_for_mode {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.warning)
                    .child(format!(
                        "{}: {effective_max} / {total_for_mode} (max {MAX_ALBUM_TRACKS})",
                        l.pick(
                            "Album space remaining",
                            "Espacio libre en el álbum",
                            "Espaço livre no álbum"
                        )
                    )),
            );
        }

        // Target subfolder + dedup resume indicator
        if matches!(
            preview.mode,
            DownloadMode::Collection | DownloadMode::SplitChapters
        ) && let Some(base) = self.settings.download_dir()
        {
            let target = preview.inspection.target_dir(preview.mode, &base);
            if let Some(sub) = target.file_name().and_then(|n| n.to_str()) {
                card = card.child(label(
                    format!("{} · {sub}", l.pick("Subfolder", "Subcarpeta", "Subpasta")),
                    p,
                ));
            }
        }

        if preview.cached_count > 0 {
            card = card.child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.end)
                    .child(format!(
                        "{} {} · {}",
                        preview.cached_count,
                        l.pick("already on disk", "ya en disco", "já no disco"),
                        l.pick(
                            "will be reused without re-downloading",
                            "se añadirán sin volver a descargar",
                            "serão reutilizadas sem baixar de novo"
                        )
                    )),
            );
        }

        // Sample preview of first 4 items in batch modes
        let sample_titles: Vec<String> = match (&preview.inspection.plan, preview.mode) {
            (SourcePlan::Collection { entries, .. }, DownloadMode::Collection) => entries
                .iter()
                .take(selected_count.min(4))
                .enumerate()
                .map(|(i, e)| format!("{:02} · {}", i + 1, truncate_filename(&e.title, 68)))
                .collect(),
            (SourcePlan::Single { chapters, .. }, DownloadMode::SplitChapters) => chapters
                .iter()
                .take(selected_count.min(4))
                .map(|ch| {
                    format!(
                        "{:02} · {} ({})",
                        ch.index,
                        truncate_filename(&ch.title, 58),
                        download::format_duration(ch.end_secs - ch.start_secs)
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        if !sample_titles.is_empty() {
            let mut list = div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(9.))
                .bg(p.bg.opacity(0.45))
                .font_family("IBM Plex Mono")
                .text_size(px(11.5))
                .text_color(p.text_secondary);
            for line in &sample_titles {
                list = list.child(div().child(line.clone()));
            }
            if selected_count > sample_titles.len() {
                let rest = selected_count - sample_titles.len();
                list = list.child(
                    div()
                        .text_color(p.text_muted)
                        .child(format!("… +{rest} {}", l.pick("more", "más", "mais"))),
                );
            }
            card = card.child(list);
        }

        // Honest engineering warnings
        if selected_count > LARGE_PLAYLIST_WARN_THRESHOLD {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.warning)
                    .child(l.pick(
                        "100+ tracks · YouTube may rate-limit without login, FLAC uses several GB, and Project Zomboid recommends 40–100 active tracks per pack.",
                        "100+ pistas · YouTube puede limitar peticiones sin sesión, FLAC ocupa varios GB y Project Zomboid recomienda 40–100 pistas activas por pack.",
                        "100+ faixas · O YouTube pode limitar requisições sem login, FLAC ocupa vários GB e o Project Zomboid recomenda 40–100 faixas ativas por pacote.",
                    )),
            );
        }

        if preview.mode == DownloadMode::SingleWhole
            && let SourcePlan::Single { entry, .. } = &preview.inspection.plan
            && let Some(dur) = entry.duration_secs
            && dur >= LONG_TRACK_WARN_SECS
        {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.warning)
                    .child(format!(
                        "{} ({}) · {}",
                        l.pick("Long single audio", "Audio largo sin dividir", "Áudio longo único"),
                        download::format_duration(dur),
                        l.pick(
                            "high FMOD RAM in Project Zomboid and large temp disk usage during export.",
                            "alto uso de RAM FMOD en Project Zomboid y varios GB temporales al exportar.",
                            "alto uso de RAM FMOD no Project Zomboid e muito espaço temporário ao exportar.",
                        )
                    )),
            );
        }

        if preview.mode == DownloadMode::Collection
            && matches!(
                preview.inspection.plan,
                SourcePlan::Collection {
                    is_dynamic_mix: true,
                    ..
                }
            )
        {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text_muted)
                    .child(l.pick(
                        "YouTube Mixes are dynamic queues generated without browser login; exact size and order depend on YouTube.",
                        "Los Mix de YouTube son colas dinámicas generadas sin sesión del navegador; el tamaño y orden dependen de YouTube.",
                        "Mixes do YouTube são filas dinâmicas geradas sem login do navegador; o tamanho e a ordem dependem do YouTube.",
                    )),
            );
        }

        card
    }

    fn render_download_outcome(
        &self,
        outcome: &DownloadOutcome,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let l = self.settings.language;
        let dir = outcome.target_dir.clone();
        let mut summary_parts = vec![format!(
            "{} {}",
            outcome.added,
            l.pick("added", "añadidas", "adicionadas")
        )];
        if outcome.reused > 0 {
            summary_parts.push(format!(
                "{} {}",
                outcome.reused,
                l.pick("reused", "reutilizadas", "reutilizadas")
            ));
        }
        if !outcome.failures.is_empty() {
            summary_parts.push(format!(
                "{} {}",
                outcome.failures.len(),
                l.pick("failed", "fallidas", "falharam")
            ));
        }

        let mut box_div = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.field)
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if outcome.rate_limited || !outcome.failures.is_empty() {
                                p.warning
                            } else {
                                p.end
                            })
                            .child(summary_parts.join(" · ")),
                    )
                    .child(if outcome.cancelled {
                        pill(
                            l.pick("Cancelled", "Cancelado", "Cancelado"),
                            p.text_secondary,
                            p.card_raised,
                        )
                    } else if outcome.rate_limited {
                        pill(
                            l.pick("Rate limited", "Límite YouTube", "Limite YouTube"),
                            p.warning,
                            p.warning.opacity(0.16),
                        )
                    } else {
                        pill(
                            l.pick("Partial", "Parcial", "Parcial"),
                            p.warning,
                            p.warning.opacity(0.16),
                        )
                    }),
            );

        if let Some(reason) = &outcome.stopped_early_reason {
            box_div = box_div.child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.warning)
                    .child(reason.clone()),
            );
        } else if outcome.cancelled && outcome.added > 0 {
            box_div = box_div.child(label(
                l.pick(
                    "Completed tracks were saved to disk and kept in your album. Click Resume later to finish.",
                    "Las pistas completadas se guardaron en disco y se conservaron en el álbum. Pulsa Reanudar cuando quieras terminar.",
                    "As faixas concluídas foram salvas no disco e mantidas no álbum. Clique em Retomar quando quiser terminar.",
                ),
                p,
            ));
        }

        if let Some(fatal) = &outcome.fatal_error {
            box_div = box_div.child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.danger)
                    .child(fatal.clone()),
            );
        }

        if !outcome.failures.is_empty() {
            let mut fail_list = div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .font_family("IBM Plex Mono")
                .text_size(px(11.))
                .text_color(p.text_muted);
            for f in outcome.failures.iter().take(3) {
                fail_list = fail_list.child(div().child(format!(
                    "× {} · {}",
                    truncate_filename(&f.title, 34),
                    truncate_filename(&f.reason, 48)
                )));
            }
            if outcome.failures.len() > 3 {
                let extra = outcome.failures.len() - 3;
                fail_list = fail_list.child(div().child(format!(
                    "… +{extra} {}",
                    l.pick("more errors", "errores más", "mais erros")
                )));
            }
            box_div = box_div.child(fail_list);
        }

        box_div.child(
            row()
                .child(
                    button(
                        "open-dl-dir",
                        l.pick("Open folder", "Abrir carpeta", "Abrir pasta"),
                        p,
                        false,
                    )
                    .on_click(move |_, _, _| open_path(&dir)),
                )
                .child(
                    button(
                        "go-editor",
                        l.pick("Go to editor", "Ir al editor", "Ir para o editor"),
                        p,
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Editor, cx))),
                ),
        )
    }

    fn download_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let working = self.download.is_busy();
        let has_preview = self.download.preview.is_some();

        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(heading(l.pick(
                        "Download audio",
                        "Descargar audio",
                        "Baixar áudio",
                    )))
                    .when(!working, |el| el.child(self.back(p, cx))),
            )
            .child(label(
                l.pick(
                    "Paste a YouTube track, playlist (100+ tracks), Mix, or chaptered mix link. Use authorized audio only.",
                    "Pega un enlace de pista, playlist (100+ temas), Mix de YouTube o mix con capítulos. Usa solo audio autorizado.",
                    "Cole um link de faixa, playlist (100+ faixas), Mix do YouTube ou mix com capítulos. Use apenas áudio autorizado.",
                ),
                p,
            ));

        if !working {
            page = page.child(
                row()
                    .child(div().flex_1().min_w_0().child(self.url_input.clone()))
                    .child(
                        button(
                            "inspect",
                            l.pick("Inspect", "Analizar", "Analisar"),
                            p,
                            !has_preview,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.begin_inspect(cx))),
                    ),
            );
        }

        page = page
            .child(row().flex_wrap().children(Format::ALL.into_iter().map(|f| {
                button(f.name(), f.name(), p, f == self.format).when(!working, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        this.format = f;
                        this.refresh_download_preview();
                        cx.notify();
                    }))
                })
            })))
            .child(label(
                l.pick(
                    "FLAC avoids another lossy encode. For 100+ tracks, OGG or Opus saves several GB on disk. The mod always exports six OGG layers.",
                    "FLAC evita otra compresión con pérdida. Para 100+ pistas, OGG u Opus ahorra varios GB en disco. El mod siempre genera seis capas OGG.",
                    "FLAC evita outra compressão com perdas. Para 100+ faixas, OGG ou Opus economiza vários GB. O mod sempre exporta seis camadas OGG.",
                ),
                p,
            ));

        if !working {
            page = page.child(self.download_folder(p, cx));
        }

        if !working && let Some(preview) = self.download.preview.as_ref() {
            page = page.child(self.render_download_preview(preview, p, cx));
        }

        if !working && let Some(outcome) = self.download.last_outcome.as_ref() {
            page = page.child(self.render_download_outcome(outcome, p, cx));
        }

        match &self.download.phase {
            DownloadPhase::Inspecting { cancel } => {
                let cancel = cancel.clone();
                page = page.child(
                    row()
                        .justify_between()
                        .child(label(
                            l.pick(
                                "Inspecting link and track list…",
                                "Analizando enlace y lista de pistas…",
                                "Analisando link e lista de faixas…",
                            ),
                            p,
                        ))
                        .child(
                            button(
                                "cancel-inspect",
                                l.pick("Cancel", "Cancelar", "Cancelar"),
                                p,
                                false,
                            )
                            .on_click(move |_, _, _| cancel.store(true, Ordering::Relaxed)),
                        ),
                );
            }
            DownloadPhase::Running { cancel, progress } => {
                let cancel = cancel.clone();
                let total = progress.total.max(1);
                let ratio = (progress.completed as f32 / total as f32).clamp(0.0, 1.0);
                let mut status_row = row().justify_between().child(
                    row()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child(stage_label(progress.stage, l)),
                        )
                        .child(pill(
                            format!("{} / {}", progress.completed, progress.total),
                            p.end,
                            p.end.opacity(0.14),
                        )),
                );
                let mut counters = row();
                if progress.reused > 0 {
                    counters = counters.child(pill(
                        format!(
                            "{} {}",
                            progress.reused,
                            l.pick("reused", "reutilizadas", "reutilizadas")
                        ),
                        p.start,
                        p.start.opacity(0.16),
                    ));
                }
                if progress.failed > 0 {
                    counters = counters.child(pill(
                        format!(
                            "{} {}",
                            progress.failed,
                            l.pick("failed", "fallidas", "falharam")
                        ),
                        p.warning,
                        p.warning.opacity(0.16),
                    ));
                }
                status_row = status_row.child(counters);

                let current = if progress.current_title.is_empty() {
                    l.pick("Preparing…", "Preparando…", "Preparando…")
                        .to_owned()
                } else {
                    truncate_filename(&progress.current_title, 76)
                };

                page = page.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.field)
                        .child(status_row)
                        .child(label(current, p))
                        .child(
                            div()
                                .w_full()
                                .h(px(7.))
                                .rounded(px(99.))
                                .bg(p.bg.opacity(0.6))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(ratio.max(0.03)))
                                        .rounded(px(99.))
                                        .bg(linear_gradient(
                                            90.0,
                                            linear_color_stop(p.start, 0.0),
                                            linear_color_stop(p.end, 1.0),
                                        )),
                                ),
                        )
                        .child(
                            row()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.text_muted)
                                        .child(l.pick(
                                            "Tracks are added as they finish. Cancelling keeps completed tracks.",
                                            "Las pistas se añaden al completarse. Cancelar conserva las ya descargadas.",
                                            "As faixas são adicionadas ao concluir. Cancelar mantém as já baixadas.",
                                        )),
                                )
                                .child(
                                    button(
                                        "cancel-download",
                                        l.pick("Cancel", "Cancelar", "Cancelar"),
                                        p,
                                        false,
                                    )
                                    .on_click(move |_, _, _| cancel.store(true, Ordering::Relaxed)),
                                ),
                        ),
                );
            }
            DownloadPhase::Idle => {
                if let Some(preview) = self.download.preview.as_ref() {
                    let remaining = self.remaining_album_slots();
                    let count = preview
                        .limit
                        .min(preview.inspection.total_items_for_mode(preview.mode))
                        .min(remaining);
                    if count == 0 {
                        page = page.child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.warning)
                                .child(l.pick(
                                    "Album already has 999 tracks. Remove some before adding more.",
                                    "El álbum ya tiene 999 pistas. Quita algunas antes de añadir más.",
                                    "O álbum já tem 999 faixas. Remova algumas antes de adicionar mais.",
                                )),
                        );
                    } else {
                        let cta = if preview.cached_count >= count {
                            if count == 1 {
                                l.pick("Add from disk", "Añadir desde disco", "Adicionar do disco")
                                    .to_owned()
                            } else {
                                format!(
                                    "{} ({count})",
                                    l.pick(
                                        "Add from disk",
                                        "Añadir desde disco",
                                        "Adicionar do disco"
                                    )
                                )
                            }
                        } else if preview.cached_count > 0 {
                            format!(
                                "{} ({count})",
                                l.pick("Resume & add", "Reanudar y añadir", "Retomar e adicionar")
                            )
                        } else if count == 1 {
                            l.pick(
                                "Download and add",
                                "Descargar y añadir",
                                "Baixar e adicionar",
                            )
                            .to_owned()
                        } else {
                            format!(
                                "{} ({count})",
                                l.pick(
                                    "Download and add",
                                    "Descargar y añadir",
                                    "Baixar e adicionar"
                                )
                            )
                        };
                        page =
                            page.child(row().child(
                                button("fetch", cta, p, true).on_click(
                                    cx.listener(|this, _, _, cx| this.begin_download(cx)),
                                ),
                            ));
                    }
                } else {
                    page = page.child(label(
                        l.pick(
                            "Click Inspect to detect single tracks, playlists (100+ songs), YouTube Mixes, or chaptered mixes before downloading.",
                            "Pulsa Analizar para detectar pistas, playlists (100+ canciones), Mixes de YouTube o mixes con capítulos antes de descargar.",
                            "Clique em Analisar para detectar faixas, playlists (100+ músicas), Mixes do YouTube ou mixes com capítulos antes de baixar.",
                        ),
                        p,
                    ));
                }
            }
        }

        page
    }

    fn pick_upgrade_pack(&mut self, cx: &mut Context<Self>) {
        let initial = self
            .upgrade
            .path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_owned))
            .or_else(|| self.locations.workshop.clone());
        self.run_dialog(
            cx,
            move || {
                let mut dialog = rfd::FileDialog::new();
                if let Some(d) = initial.filter(|d| d.is_dir()) {
                    dialog = dialog.set_directory(d);
                }
                dialog.pick_folder()
            },
            |this, picked, cx| {
                if let Some(dir) = picked {
                    this.begin_inspect_pack(dir, cx);
                }
            },
        );
    }

    fn begin_inspect_pack(&mut self, dir: std::path::PathBuf, cx: &mut Context<Self>) {
        if self.upgrade.is_busy() || self.exporting || self.download.is_busy() {
            return;
        }
        let l = self.settings.language;
        self.upgrade.path = Some(dir.clone());
        self.upgrade.pack = None;
        self.upgrade.report = None;
        self.upgrade.phase = UpgradePhase::Inspecting;
        self.panel_error = None;
        cx.notify();

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(album::inspect_existing_pack(&dir, l));
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                match rx.try_recv() {
                    Ok(res) => {
                        let _ = this.update(cx, |studio, cx| {
                            studio.upgrade.phase = UpgradePhase::Idle;
                            match res {
                                Ok(pack) => {
                                    studio.upgrade.target_visibility = match &pack.kind {
                                        PackKind::Workshop { visibility, .. } => *visibility,
                                        PackKind::Standalone => None,
                                    };
                                    studio.upgrade.pack = Some(pack);
                                }
                                Err(e) => {
                                    studio.panel_error = Some(format!("{e:#}"));
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |studio, cx| {
                            studio.upgrade.phase = UpgradePhase::Idle;
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn begin_upgrade_pack(&mut self, cx: &mut Context<Self>) {
        if self.upgrade.is_busy() || self.exporting || self.download.is_busy() || self.dialog_open {
            return;
        }
        let Some(dir) = self.upgrade.path.clone() else {
            return;
        };
        let target_vis = self.upgrade.target_visibility;
        let l = self.settings.language;
        let total = self
            .upgrade
            .pack
            .as_ref()
            .map_or(1, |p| p.missing_bass.len().max(1));
        self.upgrade.report = None;
        self.upgrade.phase = UpgradePhase::Running {
            done: 0,
            total,
            current: String::new(),
        };
        self.panel_error = None;
        cx.notify();

        enum Ev {
            Progress(usize, usize, String),
            Done(anyhow::Result<UpgradeReport>),
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = album::upgrade_existing_pack(&dir, target_vis, l, |d, t, s| {
                let _ = tx.send(Ev::Progress(d, t, s));
            });
            let _ = tx.send(Ev::Done(res));
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let mut latest = None;
                let mut finished = None;
                let mut disconnected = false;
                loop {
                    match rx.try_recv() {
                        Ok(Ev::Progress(d, t, s)) => latest = Some((d, t, s)),
                        Ok(Ev::Done(res)) => {
                            finished = Some(res);
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
                let ok = this.update(cx, |studio, cx| {
                    if let Some((done, total, current)) = latest
                        && let UpgradePhase::Running {
                            done: d,
                            total: t,
                            current: c,
                        } = &mut studio.upgrade.phase
                    {
                        *d = done;
                        *t = total;
                        *c = current;
                    }
                    if let Some(res) = finished.take() {
                        studio.upgrade.phase = UpgradePhase::Idle;
                        match res {
                            Ok(report) => {
                                let refreshed = album::inspect_existing_pack(&report.path, l).ok();
                                studio.upgrade.pack = refreshed;
                                studio.upgrade.report = Some(report);
                            }
                            Err(e) => {
                                studio.panel_error = Some(format!("{e:#}"));
                            }
                        }
                    } else if disconnected {
                        studio.upgrade.phase = UpgradePhase::Idle;
                        studio.panel_error = Some(
                            l.pick(
                                "Pack update interrupted",
                                "Actualización del pack interrumpida",
                                "Atualização do pacote interrompida",
                            )
                            .into(),
                        );
                    }
                    cx.notify();
                });
                if ok.is_err() || disconnected {
                    break;
                }
                let still_running = this
                    .read_with(cx, |s, _| {
                        matches!(s.upgrade.phase, UpgradePhase::Running { .. })
                    })
                    .unwrap_or(false);
                if !still_running {
                    break;
                }
            }
        })
        .detach();
    }

    fn upgrade_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let busy = self.upgrade.is_busy();
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(heading(l.pick(
                        "Update existing pack",
                        "Actualizar pack existente",
                        "Atualizar pacote existente",
                    )))
                    .when(!busy, |el| el.child(self.back(p, cx))),
            )
            .child(label(
                l.pick(
                    "Upgrade an existing Workshop draft (private or public) or standalone mod in place: adds Bass DSP, reverbFactor/reverbMaxRange, RadioMagicAudioBytes, and Build 42.23+ versionMin while keeping Workshop ID, tags, and custom descriptions.",
                    "Actualiza un borrador de Workshop (privado o público) o un mod local: añade el DSP Bass, reverbFactor/reverbMaxRange, RadioMagicAudioBytes y versionMin 42.23+ conservando el ID de Workshop, etiquetas y descripciones personalizadas.",
                    "Atualize um rascunho do Workshop (privado ou público) ou mod local: adiciona DSP Bass, reverbFactor/reverbMaxRange, RadioMagicAudioBytes e versionMin 42.23+ preservando ID do Workshop, tags e descrições.",
                ),
                p,
            ));

        if !busy {
            page = page.child(
                row()
                    .justify_between()
                    .child(label(
                        self.upgrade.path.as_ref().map_or_else(
                            || {
                                l.pick(
                                    "No folder selected",
                                    "Ninguna carpeta elegida",
                                    "Nenhuma pasta selecionada",
                                )
                                .to_owned()
                            },
                            |path| path.display().to_string(),
                        ),
                        p,
                    ))
                    .child(
                        button(
                            "pick-upgrade-pack",
                            l.pick("Choose pack folder", "Elegir carpeta", "Escolher pasta"),
                            p,
                            self.upgrade.pack.is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.pick_upgrade_pack(cx))),
                    ),
            );
        }

        if let Some(pack) = &self.upgrade.pack {
            let layout = if pack.legacy_10_layer {
                l.pick("10-layer legacy", "Legado 10 capas", "Legado 10 camadas")
            } else if pack.missing_bass.is_empty() {
                l.pick("6 layers", "6 capas", "6 camadas")
            } else {
                l.pick("5 layers", "5 capas", "5 camadas")
            };
            let mut badges = row()
                .flex_wrap()
                .child(pill(
                    format!("{} CD", pack.track_keys.len()),
                    p.start,
                    p.start.opacity(0.16),
                ))
                .child(pill(layout, p.end, p.end.opacity(0.14)));

            match &pack.kind {
                PackKind::Workshop {
                    workshop_id,
                    visibility,
                    raw_visibility,
                    tags,
                } => {
                    let vis_str = visibility
                        .map(Visibility::name)
                        .or(raw_visibility.as_deref())
                        .unwrap_or("unknown");
                    badges = badges.child(pill(
                        format!("Workshop · {vis_str}"),
                        p.text_primary,
                        p.card_raised,
                    ));
                    if let Some(id) = workshop_id {
                        badges = badges.child(pill(format!("ID {id}"), p.end, p.end.opacity(0.14)));
                    }
                    if let Some(t) = tags.as_deref().filter(|s| !s.is_empty()) {
                        badges = badges.child(pill(
                            truncate_filename(t, 28),
                            p.text_secondary,
                            p.card_raised,
                        ));
                    }
                }
                PackKind::Standalone => {
                    badges = badges.child(pill(
                        l.pick("Standalone mod", "Mod independiente", "Mod avulso"),
                        p.text_primary,
                        p.card_raised,
                    ));
                }
            }

            let ver_text = match (&pack.version_min, &pack.version_max) {
                (Some(min), Some(max)) => format!("min={min}, max={max} → min=42.23+"),
                (Some(min), None) if pack.version_needs_update => {
                    format!("min={min} → min=42.23+")
                }
                (Some(min), None) => format!("min={min}+ (OK)"),
                _ => "missing → min=42.23+".to_owned(),
            };

            let mut card = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(14.))
                .rounded(px(14.))
                .bg(p.field)
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_primary)
                        .child(format!("{} · {}", pack.title, pack.mod_id)),
                )
                .child(badges)
                .child(label(
                    format!(
                        "{}: {}",
                        l.pick("Bass DSP", "DSP Bass", "DSP Bass"),
                        if pack.missing_bass.is_empty() && pack.missing_bass_scripts.is_empty() {
                            l.pick("Up to date", "Al día", "Atualizado").to_owned()
                        } else {
                            format!(
                                "+{} {} · {} {}",
                                pack.missing_bass.len(),
                                l.pick("OGG to render", "OGG por generar", "OGG a gerar"),
                                pack.missing_bass_scripts.len(),
                                l.pick("script entries", "entradas script", "entradas script")
                            )
                        }
                    ),
                    p,
                ))
                .child(label(
                    format!(
                        "{}: {} · {}: {}",
                        l.pick("Reverb script", "Script reverb", "Script reverb"),
                        if pack.scripts_need_reverb == 0 {
                            l.pick("Up to date", "Al día", "Atualizado").to_owned()
                        } else {
                            format!(
                                "{} {}",
                                pack.scripts_need_reverb,
                                l.pick(
                                    "clips to update",
                                    "clips por actualizar",
                                    "clipes a atualizar"
                                )
                            )
                        },
                        l.pick("Audio sizes", "Tamaños de audio", "Tamanhos de áudio"),
                        if pack.has_audio_bytes {
                            format!("{} (OK)", pack.audio_file_count)
                        } else {
                            format!("{} (add)", pack.audio_file_count)
                        }
                    ),
                    p,
                ))
                .child(label(
                    format!(
                        "{}: {ver_text}{}",
                        l.pick("Game version", "Versión del juego", "Versão do jogo"),
                        if pack.missing_require {
                            " · +require=RadioMagic"
                        } else {
                            ""
                        }
                    ),
                    p,
                ));

            if !pack.missing_bass.is_empty() {
                card = card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.warning)
                        .child(l.pick(
                            "Note: missing _Bass.ogg files are synthesized from existing _Clean.ogg (lossy-to-lossy). For maximum fidelity, re-export your JSON project from original FLAC/WAV files.",
                            "Nota: los _Bass.ogg faltantes se generan desde _Clean.ogg (con pérdida sobre pérdida). Para máxima fidelidad, reexporta tu proyecto JSON desde los FLAC/WAV originales.",
                            "Nota: os _Bass.ogg ausentes são gerados de _Clean.ogg (perda sobre perda). Para fidelidade máxima, reexporte seu projeto JSON dos FLAC/WAV originais.",
                        )),
                );
            }
            if pack.legacy_10_layer {
                card = card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.text_muted)
                        .child(l.pick(
                            "Legacy 10-layer pack: existing *Cabin/*Far clips are preserved (11 files/track after adding Bass). Rebuild from original files for a smaller 6-layer pack.",
                            "Pack legado de 10 capas: se conservan los clips *Cabin/*Far existentes (11 archivos/pista al añadir Bass). Reexporta desde los originales para un pack de 6 capas más ligero.",
                            "Pacote legado de 10 camadas: os clipes *Cabin/*Far são mantidos (11 arquivos/faixa com Bass). Reexporte dos originais para 6 camadas mais leves.",
                        )),
                );
            }
            if pack.missing_clean_count > 0 {
                card = card.child(div().text_size(px(12.)).text_color(p.danger).child(format!(
                    "{} {}",
                    pack.missing_clean_count,
                    l.pick(
                        "track(s) missing _Clean audio file; skipped for Bass generation.",
                        "pista(s) sin archivo _Clean; omitidas al generar Bass.",
                        "faixa(s) sem arquivo _Clean; ignoradas ao gerar Bass."
                    )
                )));
            }

            if matches!(pack.kind, PackKind::Workshop { .. }) && !busy {
                let current_vis = self.upgrade.target_visibility;
                card =
                    card.child(
                        row()
                            .child(label(
                                l.pick(
                                    "workshop.txt visibility:",
                                    "Visibilidad workshop.txt:",
                                    "Visibilidade workshop.txt:",
                                ),
                                p,
                            ))
                            .children([Visibility::Private, Visibility::Public].into_iter().map(
                                |v| {
                                    let text = match v {
                                        Visibility::Private => {
                                            l.pick("Private", "Privado", "Privado")
                                        }
                                        Visibility::Public => {
                                            l.pick("Public", "Público", "Público")
                                        }
                                    };
                                    button(text, text, p, current_vis == Some(v)).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.upgrade.target_visibility = Some(v);
                                            cx.notify();
                                        }),
                                    )
                                },
                            )),
                    );
            }

            page = page.child(card);
        }

        if let Some(report) = &self.upgrade.report
            && !busy
        {
            let open_dir = report.path.clone();
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(p.field)
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.end)
                            .child(format!(
                                "{} · Bass +{} · Reverb {} · Audio {}",
                                l.pick("Pack updated", "Pack actualizado", "Pacote atualizado"),
                                report.bass_rendered,
                                report.reverb_updated,
                                report.audio_entries
                            )),
                    )
                    .child(
                        row().child(
                            button(
                                "open-upgraded",
                                l.pick("Open folder", "Abrir carpeta", "Abrir pasta"),
                                p,
                                false,
                            )
                            .on_click(move |_, _, _| open_path(&open_dir)),
                        ),
                    ),
            );
        }

        match &self.upgrade.phase {
            UpgradePhase::Inspecting => {
                page = page.child(label(
                    l.pick("Inspecting pack…", "Analizando pack…", "Analisando pacote…"),
                    p,
                ));
            }
            UpgradePhase::Running {
                done,
                total,
                current,
            } => {
                let ratio = (*done as f32 / (*total).max(1) as f32).clamp(0.0, 1.0);
                page = page.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.field)
                        .child(label(format!("{done} / {total} · {current}"), p))
                        .child(
                            div()
                                .w_full()
                                .h(px(7.))
                                .rounded(px(99.))
                                .bg(p.bg.opacity(0.6))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(ratio.max(0.03)))
                                        .rounded(px(99.))
                                        .bg(linear_gradient(
                                            90.,
                                            linear_color_stop(p.start, 0.),
                                            linear_color_stop(p.end, 1.),
                                        )),
                                ),
                        ),
                );
            }
            UpgradePhase::Idle => {
                if let Some(pack) = &self.upgrade.pack {
                    let needed = pack.needs_any_update(self.upgrade.target_visibility);
                    page = page.child(
                        row().child(
                            button(
                                "run-upgrade-pack",
                                if needed {
                                    l.pick(
                                        "Apply update",
                                        "Aplicar actualización",
                                        "Aplicar atualização",
                                    )
                                } else {
                                    l.pick(
                                        "Re-verify & rewrite",
                                        "Reverificar y guardar",
                                        "Reverificar e salvar",
                                    )
                                },
                                p,
                                needed,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.begin_upgrade_pack(cx))),
                        ),
                    );
                }
            }
        }

        page
    }

    fn visibility_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let dest = self
            .album
            .output
            .join(format!("RMAlbum{}", self.id_input.read(cx).value()));
        let existing = self.existing_summary.as_ref();
        let is_update = dest.exists();
        let active_vis = existing
            .and_then(|s| s.visibility)
            .unwrap_or(Visibility::Private);

        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(heading(if is_update {
                l.pick(
                    "Update existing pack",
                    "Actualizar pack existente",
                    "Atualizar pacote existente",
                )
            } else {
                l.pick(
                    "Who can see this pack?",
                    "¿Quién podrá ver el pack?",
                    "Quem poderá ver o pacote?",
                )
            }))
            .child(label(
                l.pick(
                    "This sets visibility in workshop.txt. Studio only creates or updates a local draft. Publish it separately in Project Zomboid.",
                    "Esto define la visibilidad en workshop.txt. Studio solo crea o actualiza un borrador local. La publicación se hace desde Project Zomboid.",
                    "Isso define a visibilidade em workshop.txt. O Studio só cria ou atualiza um rascunho local. Publique pelo Project Zomboid.",
                ),
                p,
            ))
            .child(label(dest.display().to_string(), p));

        if is_update {
            let mut info_badges = row().flex_wrap().child(pill(
                l.pick("Existing pack", "Pack existente", "Pacote existente"),
                p.warning,
                p.warning.opacity(0.16),
            ));
            if let Some(s) = existing {
                if let Some(id) = &s.workshop_id {
                    info_badges =
                        info_badges.child(pill(format!("ID {id}"), p.end, p.end.opacity(0.14)));
                }
                if let Some(vis) = s.raw_visibility.as_deref() {
                    info_badges = info_badges.child(pill(
                        format!("workshop: {vis}"),
                        p.text_primary,
                        p.card_raised,
                    ));
                }
                if let Some(t) = s.tags.as_deref().filter(|t| !t.is_empty()) {
                    info_badges = info_badges.child(pill(
                        truncate_filename(t, 28),
                        p.text_secondary,
                        p.card_raised,
                    ));
                }
            }
            let mut notice = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.field)
                .child(info_badges)
                .child(label(
                    l.pick(
                        "Existing Workshop ID and tags are preserved automatically.",
                        "El ID de Workshop y las etiquetas existentes se conservan automáticamente.",
                        "O ID do Workshop e as tags existentes são preservados automaticamente.",
                    ),
                    p,
                ));

            if let Some(s) = existing
                && s.track_count > self.album.tracks.len()
            {
                notice = notice.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.danger)
                        .child(format!(
                            "{} ({} → {})",
                            l.pick(
                                "Warning: fewer tracks than existing pack; CD IDs above the new count will disappear from saves",
                                "Aviso: hay menos pistas que en el pack actual; los ID de CD superiores desaparecerán de partidas guardadas",
                                "Aviso: há menos faixas que no pacote atual; IDs de CD acima do novo total desaparecerão dos saves"
                            ),
                            s.track_count,
                            self.album.tracks.len()
                        )),
                );
            }

            if existing.is_some() {
                let keep = self.keep_workshop_text;
                notice = notice.child(
                    row().child(
                        button(
                            "toggle-keep-ws",
                            if keep {
                                l.pick(
                                    "Keeping existing workshop.txt text",
                                    "Conservando texto actual de workshop.txt",
                                    "Mantendo texto atual de workshop.txt",
                                )
                            } else {
                                l.pick(
                                    "Regenerating workshop.txt text",
                                    "Regenerando texto de workshop.txt",
                                    "Regerando texto de workshop.txt",
                                )
                            },
                            p,
                            keep,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.keep_workshop_text = !this.keep_workshop_text;
                            cx.notify();
                        })),
                    ),
                );
            }
            page = page.child(notice);
        }

        page.child(
            row().justify_between().child(self.back(p, cx)).child(
                row().children(
                    [Visibility::Private, Visibility::Public]
                        .into_iter()
                        .map(|v| {
                            let private = matches!(v, Visibility::Private);
                            let text = match (is_update, private) {
                                (true, true) => l.pick(
                                    "Update private",
                                    "Actualizar privado",
                                    "Atualizar privado",
                                ),
                                (true, false) => l.pick(
                                    "Update public",
                                    "Actualizar público",
                                    "Atualizar público",
                                ),
                                (false, true) => {
                                    l.pick("Generate private", "Generar privado", "Gerar privado")
                                }
                                (false, false) => {
                                    l.pick("Generate public", "Generar público", "Gerar público")
                                }
                            };
                            let highlight = if is_update { v == active_vis } else { private };
                            button(text, text, p, highlight).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.album.visibility = v;
                                    this.navigate(Page::Editor, cx);
                                    this.start_export(cx);
                                },
                            ))
                        }),
                ),
            ),
        )
    }

    pub fn render_panel(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let content = match self.page {
            Page::Tour(step) => self.tour(step, p, cx),
            Page::Settings => self.settings_page(p, cx),
            Page::Download => self.download_page(p, cx),
            Page::Visibility => self.visibility_page(p, cx),
            Page::Upgrade => self.upgrade_page(p, cx),
            Page::Editor => return div(),
        };
        div()
            .size_full()
            .font_family("Space Grotesk")
            .text_color(p.text_primary)
            .bg(linear_gradient(
                135.,
                linear_color_stop(p.card_raised, 0.),
                linear_color_stop(p.bg, 0.65),
            ))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("panel")
                    .overflow_y_scroll()
                    .max_h_full()
                    .w(px(832.))
                    .p(px(32.))
                    .rounded(px(22.))
                    .bg(p.overlay)
                    .shadow(card_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(
                        row()
                            .justify_between()
                            .font_family("IBM Plex Mono")
                            .text_size(px(12.))
                            .text_color(p.end)
                            .child("RADIO MAGIC   /   STUDIO")
                            .child("99.4 FM"),
                    )
                    .child(content)
                    .when_some(self.panel_error.clone(), |el, err| {
                        el.child(div().text_size(px(13.)).text_color(p.danger).child(err))
                    }),
            )
    }
}

impl StudioView {
    fn finish_tour(&mut self, cx: &mut Context<Self>) {
        self.navigate(Page::Editor, cx);
        self.settings.tour_finished = true;
        self.save_settings();
        if let Some(error) = self.panel_error.take() {
            self.status_msg = error;
            self.status_is_error = true;
        }
    }

    fn tour(&self, step: usize, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let steps = [
            (l.pick("Welcome to Radio Magic","Te damos la bienvenida","Boas-vindas ao Radio Magic"),
             l.pick("Turn your music into collectible CDs for Project Zomboid. Pick your language and take a short tour of Studio.","Convierte tu música en CD coleccionables para Project Zomboid. Elige tu idioma y conoce las funciones de Studio.","Transforme sua música em CDs colecionáveis para Project Zomboid. Escolha seu idioma e conheça as funções do Studio.")),
            (l.pick("Cover and title","Portada y título","Capa e título"),
             l.pick("Drop a JPG or PNG onto the editor and name your album. The cover is cropped to a square around its center.","Arrastra un JPG o PNG al editor y ponle título al álbum. La portada se recorta en un cuadrado centrado.","Arraste um JPG ou PNG para o editor e dê um título ao álbum. A capa será cortada em um quadrado centralizado.")),
            (l.pick("Album ID","ID del álbum","ID do álbum"),
             l.pick("Choose Auto or enter 2–24 letters and digits starting with a letter. Keep this ID for updates. Fill in both English and Spanish descriptions.","Pulsa Auto o usa de 2 a 24 letras y números, empezando por una letra. Conserva el ID al actualizar. Completa las descripciones en inglés y español.","Use Auto ou digite de 2 a 24 letras e números, começando com uma letra. Mantenha o ID nas atualizações. Preencha as descrições em inglês e espanhol.")),
            (l.pick("Local tracks","Pistas locales","Faixas locais"),
             l.pick("Use Add Tracks or drop audio into the list. Filter by title and use Play to listen in your default player.","Usa Añadir o arrastra el audio a la lista. Filtra por título y pulsa Oír para escuchar en el reproductor predeterminado.","Use Adicionar ou arraste o áudio para a lista. Filtre pelo título e clique em Ouvir para abrir o reprodutor padrão.")),
            (l.pick("Download","Descargar","Baixar"),
             l.pick("Paste an authorized track, playlist (100+ songs), YouTube Mix or chaptered mix in Download. Click Inspect to choose limit or chapter split. Completed tracks are saved per subfolder and resume without duplicates.","En Descargar, pega una pista, playlist (100+ temas), Mix de YouTube o mix con capítulos autorizado. Pulsa Analizar para elegir límite o división por capítulos. Se guardan en subcarpeta y se pueden reanudar sin duplicados.","Em Baixar, cole uma faixa, playlist (100+ músicas), Mix do YouTube ou mix com capítulos autorizado. Clique em Analisar para definir o limite ou dividir por capítulos. Os arquivos ficam em subpasta e podem ser retomados sem duplicatas.")),
            (l.pick("Track order","Orden de pistas","Ordem das faixas"),
             l.pick("Click a title to rename it. Move tracks up or down before exporting. Each position becomes a permanent CD number.","Pulsa un título para editarlo. Usa Subir y Bajar antes de generar el pack. Cada posición se convierte en el número permanente de un CD.","Clique no título para editar. Use Subir e Descer antes de gerar o pacote. Cada posição vira o número permanente de um CD.")),
            (l.pick("Sound profile","Perfil de sonido","Perfil de áudio"),
             l.pick("Optimized reduces memory use. Classic keeps more music layers at 48 kHz. Both generate six OGG layers per track (incl. Bass).","Optimizado reduce el uso de memoria. Clásico conserva más capas de música a 48 kHz. Ambos generan seis capas OGG por pista (incl. Bass).","Otimizado reduz o uso de memória. Clássico mantém mais camadas musicais a 48 kHz. Ambos geram seis camadas OGG por faixa (incl. Bass).")),
            (l.pick("Save your project","Guarda el proyecto","Salve o projeto"),
             l.pick("Save Project stores paths and titles in JSON. Keep the original files in place. Use Open to resume editing.","Guardar proyecto conserva rutas y títulos en un JSON. Mantén los archivos originales en su sitio y usa Abrir para continuar.","Salvar projeto guarda caminhos e títulos em JSON. Mantenha os originais no lugar e use Abrir para continuar.")),
            (l.pick("Generate your pack","Genera tu pack","Gere seu pacote"),
             l.pick("Check the output folder and choose private or public. Both create a local Workshop draft. Use Settings to change the theme, restore the detected path or replay this guide.","Revisa la carpeta de salida y elige privado o público. Ambos generan un borrador local de Workshop. En Ajustes puedes cambiar el tema, recuperar la ruta detectada o repetir la guía.","Confira a pasta de destino e escolha privado ou público. Ambos criam um rascunho local do Workshop. Em Configurações você pode mudar o tema, restaurar a pasta detectada ou rever o guia."))
        ];
        let (title, body) = steps[step];
        let last = step + 1 == steps.len();
        let next = if step == 0 {
            l.pick("Start guide", "Iniciar guía", "Começar guia")
        } else if last {
            l.pick("Open Studio", "Abrir Studio", "Abrir Studio")
        } else {
            l.pick("Next", "Siguiente", "Próximo")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .gap(px(18.))
                            .when(step == 0, |el| {
                                el.child(
                                    gpui::img(self.logo.clone()).size(px(76.)).rounded(px(16.)),
                                )
                            })
                            .child(heading(title)),
                    )
                    .when(step > 0, |el| {
                        el.child(label(format!("{step:02} / {:02}", steps.len() - 1), p))
                    }),
            )
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(26.))
                    .text_color(p.text_secondary)
                    .min_h(px(78.))
                    .child(body),
            )
            .when(step == 0, |el| el.child(self.languages(p, cx)))
            .when(step > 0, |el| {
                el.child(row().children((1..steps.len()).map(|i| {
                    div().flex_1().h(px(4.)).rounded_full().bg(if i <= step {
                        p.end
                    } else {
                        p.card_raised
                    })
                })))
            })
            .child(
                row()
                    .justify_between()
                    .child(row().when(!last, |el| {
                        el.child(
                            button("skip", l.pick("Skip", "Omitir", "Pular"), p, false)
                                .on_click(cx.listener(|this, _, _, cx| this.finish_tour(cx))),
                        )
                    }))
                    .child(
                        row()
                            .when(step > 0, |el| {
                                el.child(
                                    button(
                                        "previous",
                                        l.pick("Previous", "Anterior", "Anterior"),
                                        p,
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.navigate(Page::Tour(step - 1), cx)
                                        },
                                    )),
                                )
                            })
                            .child(button("next", next, p, true).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if last {
                                        this.finish_tour(cx);
                                    } else {
                                        this.navigate(Page::Tour(step + 1), cx);
                                    }
                                },
                            ))),
                    ),
            )
    }
}
