use crate::{
    StudioView,
    album::Visibility,
    card_shadow,
    download::{self, Format},
    open_path,
    settings::Language,
    theme::{Palette, ThemeId},
};
use gpui::{
    Context, Div, FontWeight, SharedString, Stateful, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Editor,
    Tour(usize),
    Settings,
    Download,
    Visibility,
}

pub fn button(
    id: &'static str,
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

impl StudioView {
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.exporting || self.dialog_open {
            return;
        }
        self.commit_track_edit(cx);
        self.panel_error = None;
        self.page = page;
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
                            }
                        },
                    );
                })),
            )
    }

    fn begin_download(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open || self.cancel.is_some() {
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
        let url = self.url_input.read(cx).value().to_owned();
        let format = self.format;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        self.panel_error = None;
        self.run_dialog(
            cx,
            move || download::fetch(&url, format, &dest, &cancel, l),
            move |this, result, cx| {
                let cancelled = this
                    .cancel
                    .take()
                    .is_some_and(|c| c.load(Ordering::Relaxed));
                match result {
                    Ok((path, title)) => {
                        this.status_msg = format!(
                            "{} · {title}",
                            l.pick("Added", "Pista añadida", "Faixa adicionada")
                        );
                        this.status_is_error = false;
                        this.album.tracks.push((path, title));
                        this.url_input.update(cx, |i, cx| i.set_value("", cx));
                        this.search_input.update(cx, |i, cx| i.set_value("", cx));
                        this.navigate(Page::Editor, cx);
                    }
                    Err(e) if !cancelled => this.panel_error = Some(format!("{e:#}")),
                    Err(_) => {}
                }
            },
        );
        cx.notify();
    }

    fn download_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        let working = self.cancel.is_some();
        div().flex().flex_col().gap(px(18.))
            .child(row().justify_between().child(heading(l.pick("Download a track","Descargar una pista","Baixar uma faixa")))
                .when(!working, |el| el.child(self.back(p,cx))))
            .child(label(l.pick("Paste a YouTube link or another yt-dlp source. One track per link. Use authorized audio only.","Pega un enlace de YouTube u otra fuente de yt-dlp. Una pista por enlace. Usa solo audio autorizado.","Cole um link do YouTube ou de outra fonte do yt-dlp. Uma faixa por link. Use apenas áudio autorizado."),p))
            .when(!working, |el| el.child(self.url_input.clone()))
            .child(row().children(Format::ALL.into_iter().map(|f| {
                button(f.name(),f.name(),p,f==self.format)
                    .when(!working, |b| b.on_click(cx.listener(move |this,_,_,cx| {
                        this.format = f;
                        cx.notify();
                    })))
            })))
            .child(label(l.pick("Recommended · FLAC avoids another lossy encode before mixing. The mod always receives five OGG layers.","Recomendado · FLAC evita otra compresión con pérdida antes de mezclar. El mod siempre recibe cinco capas OGG.","Recomendado · FLAC evita outra compressão com perdas antes da mixagem. O mod sempre recebe cinco camadas OGG."),p))
            .when(!working, |el| el.child(self.download_folder(p,cx)))
            .child(if let Some(cancel) = self.cancel.clone() {
                row().justify_between().child(label(l.pick("Downloading and converting…","Descargando y convirtiendo…","Baixando e convertendo…"),p))
                    .child(button("cancel",l.pick("Cancel","Cancelar","Cancelar"),p,false).on_click(move |_,_,_| cancel.store(true,Ordering::Relaxed)))
            } else {
                row().child(button("fetch",l.pick("Download and add","Descargar y añadir","Baixar e adicionar"),p,true)
                    .on_click(cx.listener(|this,_,_,cx| this.begin_download(cx))))
            })
    }

    fn visibility_page(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let l = self.settings.language;
        div().flex().flex_col().gap(px(20.))
            .child(heading(l.pick("Who can see this pack?","¿Quién podrá ver el pack?","Quem poderá ver o pacote?")))
            .child(label(l.pick("This sets visibility in workshop.txt. Studio only creates a local draft. Publish it separately in Project Zomboid.","Esto define la visibilidad en workshop.txt. Studio solo genera un borrador local. La publicación se hace desde Project Zomboid.","Isso define a visibilidade em workshop.txt. O Studio só cria um rascunho local. Publique pelo Project Zomboid."),p))
            .child(label(self.album.output.join(format!("RMAlbum{}", self.id_input.read(cx).value())).display().to_string(),p))
            .child(row().justify_between().child(self.back(p,cx))
                .child(row().children([Visibility::Private,Visibility::Public].into_iter().map(|v| {
                    let private = matches!(v,Visibility::Private);
                    let text = if private {l.pick("Generate private","Generar privado","Gerar privado")} else {l.pick("Generate public","Generar público","Gerar público")};
                    button(text,text,p,private).on_click(cx.listener(move |this,_,_,cx| {
                        this.album.visibility = v;
                        this.navigate(Page::Editor,cx);
                        this.start_export(cx);
                    }))
                }))))
    }

    pub fn render_panel(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let content = match self.page {
            Page::Tour(step) => self.tour(step, p, cx),
            Page::Settings => self.settings_page(p, cx),
            Page::Download => self.download_page(p, cx),
            Page::Visibility => self.visibility_page(p, cx),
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
             l.pick("Paste one authorized link in Download. Pick a format and folder. Studio saves the file there and adds it to the album.","En Descargar, pega un enlace autorizado. Elige formato y carpeta. Studio guarda allí el archivo y lo añade al álbum.","Em Baixar, cole um link autorizado. Escolha o formato e a pasta. O Studio salva o arquivo e o adiciona ao álbum.")),
            (l.pick("Track order","Orden de pistas","Ordem das faixas"),
             l.pick("Click a title to rename it. Move tracks up or down before exporting. Each position becomes a permanent CD number.","Pulsa un título para editarlo. Usa Subir y Bajar antes de generar el pack. Cada posición se convierte en el número permanente de un CD.","Clique no título para editar. Use Subir e Descer antes de gerar o pacote. Cada posição vira o número permanente de um CD.")),
            (l.pick("Sound profile","Perfil de sonido","Perfil de áudio"),
             l.pick("Optimized reduces memory use. Classic keeps more music layers at 48 kHz. Both generate five OGG layers per track.","Optimizado reduce el uso de memoria. Clásico conserva más capas de música a 48 kHz. Ambos generan cinco capas OGG por pista.","Otimizado reduz o uso de memória. Clássico mantém mais camadas musicais a 48 kHz. Ambos geram cinco camadas OGG por faixa.")),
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
