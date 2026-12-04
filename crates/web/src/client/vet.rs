use gloo_net::http::{Method, Request};
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use pethealth_common::{
    Account, ClinicSelection, Consent, Consultation, ConsultationSummary, Created, NOTICE,
    NOTICE_VERSION, Pet, Recipient, Review, ShareRequest, Shared, Status, UPLOAD_LIMIT,
    audio_format,
};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Blob, BlobPropertyBag, HtmlInputElement};

use super::recording::Capture;
use super::{
    Alert, OFFLINE, Result, StatusChip, Wave, check, get, go, read, short_date, window, write,
};

#[component]
pub fn Dashboard(profile: Account) -> impl IntoView {
    let items = RwSignal::new(None::<Vec<ConsultationSummary>>);
    let message = RwSignal::new(String::new());
    let active = profile
        .clinic
        .as_ref()
        .map(|clinic| clinic.id.clone())
        .unwrap_or_default();
    let clinic_name = profile.clinic.map(|clinic| clinic.name);
    let clinics = profile.clinics;
    let review_only = RwSignal::new(false);
    let has_clinic = !active.is_empty();
    if has_clinic {
        spawn_local(async move {
            match get("/api/consultations").await {
                Ok(data) => items.set(Some(data)),
                Err(error) => message.set(error),
            }
        });
    }

    view! {
        <div class="page-heading">
            <div><h1>"Atendimentos"</h1>{clinic_name.map(|name| view! { <p>{name}</p> })}</div>
            {has_clinic.then(|| view! { <a class="button primary" href="/vet/novo">"Nova consulta"</a> })}
        </div>
        {(!clinics.is_empty() && clinics.len() > 1).then(|| view! {
            <label class="clinic-picker">"Clínica ativa"
                <select on:change=move |event| {
                    let clinic_id = event_target_value(&event);
                    spawn_local(async move {
                        match write(Method::PUT, "/api/session/clinic", &ClinicSelection { clinic_id }).await {
                            Ok(_) => go("/vet"),
                            Err(error) => message.set(error),
                        }
                    });
                }>
                    {clinics.into_iter().map(|clinic| {
                        let selected = clinic.id == active;
                        view! { <option value=clinic.id selected=selected>{clinic.name}</option> }
                    }).collect_view()}
                </select>
            </label>
        })}
        <Alert message/>
        {if !has_clinic {
            view! { <p class="card empty">"Esta conta ainda precisa de um vínculo com uma clínica."</p> }.into_any()
        } else {
            view! { <section class="card consultation-list">
                <div class="section-heading">
                    <h2>"Consultas recentes"</h2>
                    <Show when=move || items.with(|rows| rows.as_ref().is_some_and(|rows| !rows.is_empty()))>
                        <label class="review-filter">
                            <input type="checkbox" prop:checked=move || review_only.get()
                                on:change=move |event| review_only.set(event_target_checked(&event))/>
                            "Só aguardando revisão"
                        </label>
                    </Show>
                </div>
                {move || match items.get() {
                    Some(rows) if rows.is_empty() => view! {
                        <div class="empty"><h3>"Nenhuma consulta registrada"</h3>
                        <p>"Abra uma nova consulta para apresentar o aviso ao tutor."</p></div>
                    }.into_any(),
                    Some(rows) => {
                        let filter_active = review_only.get();
                        let rows: Vec<_> = rows.into_iter()
                            .filter(|row| !filter_active || row.status == Status::Ready)
                            .collect();
                        if rows.is_empty() {
                            return view! { <div class="empty" role="status">
                                <h3>"Nenhuma consulta aguardando revisão"</h3>
                                <button type="button" class="button secondary" on:click=move |_| review_only.set(false)>
                                    "Ver todas as consultas"
                                </button>
                            </div> }.into_any();
                        }
                        view! {
                            <div class="record-columns" aria-hidden="true"><span>"Paciente"</span><span>"Data"</span><span>"Situação"</span></div>
                            <ul class="records" aria-label="Consultas recentes">
                                {rows.into_iter().map(|row| view! {
                                    <li><a href=format!("/vet/{}", row.id)>
                                        <strong class="record-pet">{row.pet_name.unwrap_or_else(|| "Pet a identificar".into())}</strong>
                                        <time datetime=row.consent_at.clone()>{short_date(&row.consent_at)}</time>
                                        <StatusChip status=row.status/>
                                    </a></li>
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    },
                    None if message.get().is_empty() => view! { <p role="status">"Carregando consultas…"</p> }.into_any(),
                    None => ().into_any(),
                }}
            </section> }.into_any()
        }}
    }
}

#[derive(Clone, Copy)]
struct Visit {
    data: RwSignal<Option<Consultation>>,
    upload_url: RwSignal<Option<String>>,
    message: RwSignal<String>,
    busy: RwSignal<bool>,
}

impl Visit {
    fn new() -> Self {
        Self {
            data: RwSignal::new(None),
            upload_url: RwSignal::new(None),
            message: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
        }
    }

    async fn watch(self, id: &str) -> Result<()> {
        loop {
            let data: Consultation = get(&format!("/api/consultations/{id}")).await?;
            let wait = matches!(data.status, Status::Queued | Status::Processing);
            self.data.set(Some(data));
            if !wait {
                return Ok(());
            }
            TimeoutFuture::new(650).await;
        }
    }

    async fn enqueue(self, id: &str) -> Result<()> {
        write(
            Method::POST,
            &format!("/api/consultations/{id}/transcribe"),
            &(),
        )
        .await?;
        self.watch(id).await
    }

    fn report(self, result: Result<()>) {
        self.busy.set(false);
        self.message.set(result.err().unwrap_or_default());
    }
}

#[component]
pub fn ConsultationPage(id: String, demo: RwSignal<bool>) -> impl IntoView {
    let visit = Visit::new();
    let is_new = id == "novo";
    let waiting = RwSignal::new(!is_new);
    if !is_new {
        spawn_local(async move {
            visit.busy.set(true);
            let result = visit.watch(&id).await;
            waiting.set(false);
            visit.report(result);
        });
    }
    let message = visit.message;
    let show_steps = move || {
        visit.data.with(|data| match data {
            Some(data) => data.status != Status::Refused,
            None => is_new,
        })
    };

    view! {
        <div class="page-heading">
            <div><a class="breadcrumb" href="/vet">"Atendimentos"</a>
                <h1>{move || visit.data.get().and_then(|data| data.pet_name).unwrap_or_else(|| {
                    if is_new { "Nova consulta".into() } else { "Atendimento".into() }
                })}</h1></div>
            {move || visit.data.get().map(|data| view! { <StatusChip status=data.status/> })}
        </div>
        <Alert message/>
        <div class="visit-grid">
            <div class="visit-content">
                {move || {
                    let Some(data) = visit.data.get() else {
                        return if waiting.get() && message.get().is_empty() {
                            view! { <div class="card" role="status">"Carregando atendimento…"</div> }.into_any()
                        } else if is_new {
                            view! { <ConsentCard visit/> }.into_any()
                        } else {
                            ().into_any()
                        };
                    };
                    match data.status {
                        Status::Refused => view! {
                            <div class="card"><h2>"Consulta sem gravação"</h2>
                                <p>"A escolha do tutor foi registrada. Você pode seguir com o atendimento."</p>
                                <a href="/vet" class="button secondary">"Voltar aos atendimentos"</a>
                            </div>
                        }.into_any(),
                        Status::AwaitingAudio => view! { <Recorder visit id=data.id demo/> }.into_any(),
                        Status::Uploaded | Status::Queued | Status::Processing | Status::Failed =>
                            view! { <Processing visit data/> }.into_any(),
                        Status::Ready | Status::Reviewed | Status::Shared => view! { <Editor visit data/> }.into_any(),
                    }
                }}
            </div>
            <Show when=show_steps>
                <aside class="card visit-guide">
                    <h2>"Etapas da consulta"</h2>
                    <ol class="steps">
                        {move || {
                            let step = match visit.data.get().map(|data| data.status) {
                                None | Some(Status::Refused) => 0,
                                Some(Status::AwaitingAudio | Status::Uploaded | Status::Queued | Status::Processing | Status::Failed) => 1,
                                Some(Status::Ready) => 2,
                                Some(Status::Reviewed | Status::Shared) => 3,
                            };
                            ["Autorização", "Gravação e transcrição", "Revisão", "Compartilhamento"]
                                .into_iter().enumerate().map(|(index, title)| view! {
                                    <li class=if index == step { "current" } else if index < step { "complete" } else { "" }
                                        aria-current=if index == step { Some("step") } else { None }>
                                        <span class="step-dot" aria-hidden="true"></span>{title}
                                    </li>
                                }).collect_view()
                        }}
                    </ol>
                </aside>
            </Show>
        </div>
    }
}

#[component]
fn ConsentCard(visit: Visit) -> impl IntoView {
    let decide = move |authorized| {
        if visit.busy.get_untracked() {
            return;
        }
        visit.busy.set(true);
        visit.message.set(String::new());
        spawn_local(async move {
            let result = async {
                let created: Created = read(
                    write(
                        Method::POST,
                        "/api/consultations",
                        &Consent {
                            authorized,
                            notice_version: NOTICE_VERSION.into(),
                        },
                    )
                    .await?,
                )
                .await?;
                let new_path = format!("/vet/{}", created.id);
                if let Ok(history) = window().history() {
                    let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&new_path));
                }
                visit.upload_url.set(created.upload_url);
                visit.data.set(Some(Consultation {
                    id: created.id,
                    status: if authorized {
                        Status::AwaitingAudio
                    } else {
                        Status::Refused
                    },
                    consent_at: js_sys::Date::new_0().to_iso_string().into(),
                    pet_name: None,
                    suggested_name: None,
                    original_text: None,
                    reviewed_text: None,
                    revision: 0,
                    shared_with: vec![],
                }));
                Ok(())
            }
            .await;
            visit.report(result);
        });
    };
    view! {
        <section class="card consent">
            <h2>"Autorização para gravação"</h2>
            <p class="muted">"Leia o aviso ao tutor antes de abrir o microfone."</p>
            <blockquote>{NOTICE}</blockquote>
            <a href="/privacidade" target="_blank" rel="noopener">"Ver informações de privacidade"</a>
            <div class="actions consent-options">
                <button class="button secondary" disabled=move || visit.busy.get() on:click=move |_| decide(true)>
                    "Autorizo gravar e transcrever"
                </button>
                <button class="button secondary" disabled=move || visit.busy.get() on:click=move |_| decide(false)>
                    "Continuar sem gravação"
                </button>
            </div>
        </section>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mic {
    Idle,
    Opening,
    Recording,
    Paused,
    Finishing,
}

impl Mic {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "Microfone desligado",
            Self::Opening => "Aguardando microfone",
            Self::Recording => "Gravando",
            Self::Paused => "Gravação pausada",
            Self::Finishing => "Preparando áudio",
        }
    }
}

#[derive(Clone, Copy)]
struct AudioSelection {
    blob: StoredValue<Option<(Blob, String)>, LocalStorage>,
    selected: RwSignal<bool>,
    label: RwSignal<String>,
}

impl AudioSelection {
    fn set(self, blob: Blob, mime: String, label: String) {
        self.blob.set_value(Some((blob, mime)));
        self.label.set(label);
        self.selected.set(true);
    }
}

fn send_audio(visit: Visit, id: String, audio: AudioSelection) {
    if visit.busy.get_untracked() {
        return;
    }
    let Some((blob, mime)) = audio.blob.get_value() else {
        return;
    };
    if !(1.0..=UPLOAD_LIMIT as f64).contains(&blob.size()) {
        visit
            .message
            .set("Escolha um áudio entre 1 byte e 100 MB.".into());
        return;
    }
    visit.busy.set(true);
    visit.message.set(String::new());
    spawn_local(async move {
        let result = async {
            let path = format!("/api/consultations/{id}");
            let current: Consultation = get(&path).await?;
            if current.status == Status::AwaitingAudio {
                let upload_url = match visit.upload_url.get_untracked() {
                    Some(url) => url,
                    None => read::<Created>(
                        write(Method::POST, &format!("{path}/upload-url"), &()).await?,
                    )
                    .await?
                    .upload_url
                    .ok_or("O envio de áudio não está disponível.")?,
                };
                visit.upload_url.set(None);
                let request = Request::put(&upload_url)
                    .header("x-pethealth-request", "1")
                    .header("content-type", &mime)
                    .body(blob)
                    .map_err(|_| "Não foi possível enviar o áudio.")?;
                check(request.send().await.map_err(|_| OFFLINE.to_owned())?).await?;
            }
            visit.enqueue(&id).await
        }
        .await;
        visit.report(result);
    });
}

#[component]
fn Recorder(visit: Visit, id: String, demo: RwSignal<bool>) -> impl IntoView {
    let mic = RwSignal::new(Mic::Idle);
    let capture: StoredValue<Option<Capture>, LocalStorage> = StoredValue::new_local(None);
    let audio = AudioSelection {
        blob: StoredValue::new_local(None),
        selected: RwSignal::new(false),
        label: RwSignal::new(String::new()),
    };
    let id = StoredValue::new(id);
    let disable_inputs = move || mic.get() != Mic::Idle || visit.busy.get();
    let use_demo = move |name: &'static str, label: &'static str| {
        visit.busy.set(true);
        visit.message.set(String::new());
        spawn_local(async move {
            let result = async {
                let response = Request::get(&format!("/demo/{name}.mp3"))
                    .send()
                    .await
                    .map_err(|_| OFFLINE.to_owned())?;
                let bytes = check(response)
                    .await?
                    .binary()
                    .await
                    .map_err(|_| "Áudio de demonstração indisponível.")?;
                let parts = js_sys::Array::new();
                parts.push(js_sys::Uint8Array::from(bytes.as_slice()).as_ref());
                let options = BlobPropertyBag::new();
                options.set_type("audio/mpeg");
                let blob = Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &options)
                    .map_err(|_| "Áudio de demonstração indisponível.")?;
                audio.set(blob, "audio/mpeg".into(), label.into());
                Ok(())
            }
            .await;
            visit.report(result);
        });
    };
    view! {
        <section class="card">
            <div class="section-heading">
                <h2>"Gravação da consulta"</h2>
                <span class="chip success">"Autorizada"</span>
            </div>
            <div class="recording-panel" class:live=move || mic.get() == Mic::Recording>
                <Wave/>
                <p role="status">{move || mic.get().label()}</p>
                <div class="actions">
                    <Show when=move || mic.get() == Mic::Idle>
                        <button class="button primary" disabled=move || visit.busy.get() on:click=move |_| {
                            mic.set(Mic::Opening);
                            visit.message.set(String::new());
                            spawn_local(async move {
                                match Capture::start().await {
                                    Ok(recorder) => { capture.set_value(Some(recorder)); mic.set(Mic::Recording); }
                                    Err(message) => { visit.message.set(message); mic.set(Mic::Idle); }
                                }
                            });
                        }>"Iniciar gravação"</button>
                    </Show>
                    <Show when=move || matches!(mic.get(), Mic::Recording | Mic::Paused)>
                        <button class="button secondary" on:click=move |_| {
                            let paused = mic.get_untracked() == Mic::Paused;
                            let result = capture.with_value(|value| value.as_ref().map(|recorder| {
                                if paused { recorder.resume() } else { recorder.pause() }
                            }));
                            match result {
                                Some(Ok(())) => mic.set(if paused { Mic::Recording } else { Mic::Paused }),
                                Some(Err(message)) => visit.message.set(message),
                                None => {}
                            }
                        }>{move || if mic.get() == Mic::Paused { "Retomar" } else { "Pausar" }}</button>
                        <button class="button primary" on:click=move |_| {
                            let mut recorder = None;
                            capture.update_value(|value| recorder = value.take());
                            let Some(recorder) = recorder else { return; };
                            mic.set(Mic::Finishing);
                            spawn_local(async move {
                                let result = recorder.finish().await.and_then(|blob| {
                                    let (mime, _) = audio_format(&blob.type_()).ok_or("Formato incompatível.")?;
                                    audio.set(blob, mime.into(), "Gravação da consulta".into());
                                    Ok(())
                                });
                                mic.set(Mic::Idle);
                                match result {
                                    Ok(()) => send_audio(visit, id.get_value(), audio),
                                    Err(message) => visit.message.set(message),
                                }
                            });
                        }>"Encerrar e transcrever"</button>
                    </Show>
                </div>
            </div>
            <div class="audio-picker">
                <label>"Usar um arquivo de áudio"<input type="file"
                    accept="audio/*,.webm,.m4a,.mp4,.flac,.ogg,.wav,.mp3"
                    disabled=disable_inputs
                    on:change=move |event| {
                        let Some(file) = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
                            .and_then(|input| input.files()).and_then(|files| files.get(0)) else { return; };
                        let filename = file.name();
                        let fallback = match filename.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
                            "webm" => "audio/webm", "m4a" | "mp4" => "audio/mp4", "ogg" => "audio/ogg",
                            "wav" => "audio/wav", "mp3" => "audio/mpeg", "flac" => "audio/flac", _ => "",
                        };
                        if let Some((mime, _)) = audio_format(&file.type_()).or_else(|| audio_format(fallback)) {
                            visit.message.set(String::new());
                            audio.set(file.unchecked_into::<Blob>(), mime.into(), filename);
                        } else {
                            visit.message.set("Selecione um formato compatível, como MP3, WAV ou WebM.".into());
                        }
                    }/></label>
                <Show when=move || demo.get()>
                    <div class="actions">
                        <button class="button quiet" disabled=disable_inputs on:click=move |_| use_demo("nome-claro", "Nome claro · Luna")>"Simular nome claro"</button>
                        <button class="button quiet" disabled=disable_inputs on:click=move |_| use_demo("nome-ambiguo", "Nome ambíguo · Luna ou Nina")>"Simular nome ambíguo"</button>
                    </div>
                </Show>
                <Show when=move || audio.selected.get()>
                    <div class="actions"><span class="audio-name">{move || audio.label.get()}</span>
                        <button class="button primary" disabled=disable_inputs on:click=move |_| send_audio(visit, id.get_value(), audio)>
                            {move || if visit.busy.get() { "Enviando áudio…" } else { "Enviar para transcrição" }}
                        </button>
                    </div>
                </Show>
            </div>
        </section>
    }
}

#[component]
fn Processing(visit: Visit, data: Consultation) -> impl IntoView {
    let id = StoredValue::new(data.id);
    let status = data.status;
    let note = match status {
        Status::Failed => "O áudio está salvo. Você pode tentar novamente.",
        Status::Uploaded => "O arquivo está pronto para entrar na fila.",
        _ => "A transcrição aparecerá aqui para revisão quando estiver pronta.",
    };
    view! {
        <section class="card processing" aria-live="polite">
            <Wave/>
            <h2>{status.label()}</h2>
            <p>{note}</p>
            <Show when=move || !visit.busy.get()>
                <button class="button secondary" on:click=move |_| {
                    if visit.busy.get_untracked() { return; }
                    visit.busy.set(true);
                    visit.message.set(String::new());
                    let id = id.get_value();
                    spawn_local(async move {
                        let result = if matches!(status, Status::Queued | Status::Processing) {
                            visit.watch(&id).await
                        } else { visit.enqueue(&id).await };
                        visit.report(result);
                    });
                }>{match status {
                    Status::Failed => "Tentar novamente", Status::Uploaded => "Iniciar transcrição", _ => "Atualizar estado",
                }}</button>
            </Show>
        </section>
    }
}

#[component]
fn Editor(visit: Visit, data: Consultation) -> impl IntoView {
    let suggestion = data.suggested_name.clone();
    let name = RwSignal::new(
        data.pet_name
            .clone()
            .or(suggestion.clone())
            .unwrap_or_default(),
    );
    let text = RwSignal::new(
        data.reviewed_text
            .clone()
            .or(data.original_text.clone())
            .unwrap_or_default(),
    );
    let original = data.original_text.unwrap_or_default();
    let id = StoredValue::new(data.id.clone());
    let revision = data.revision;
    let saved_name = StoredValue::new(data.pet_name.clone().unwrap_or_default());
    let saved_text = StoredValue::new(data.reviewed_text.unwrap_or_default());
    let clean =
        move || name.get() == saved_name.get_value() && text.get() == saved_text.get_value();

    view! {
        <section class="card review-card">
            <h2>"Revisar atendimento"</h2>
            <p class="muted">"Confirme o nome do pet e revise o texto antes de compartilhar."</p>
            <form class="fields" on:submit=move |event| {
                event.prevent_default();
                if visit.busy.get_untracked() { return; }
                visit.busy.set(true);
                visit.message.set(String::new());
                let input = Review { pet_name: name.get_untracked(), reviewed_text: text.get_untracked(), revision };
                let id = id.get_value();
                spawn_local(async move {
                    let result = async {
                        let updated = read(write(Method::PATCH, &format!("/api/consultations/{id}"), &input).await?).await?;
                        visit.data.set(Some(updated));
                        Ok(())
                    }.await;
                    visit.report(result);
                });
            }>
                <label>"Nome do pet"<input name="pet_name" type="text" maxlength="80" required
                    aria-describedby="pet-name-hint" prop:value=move || name.get() on:input=move |event| name.set(event_target_value(&event))/>
                    <small id="pet-name-hint">{suggestion.map_or_else(|| "Nome incerto ou ausente. Preencha manualmente.".into(),
                        |name| format!("Sugestão da transcrição: {name}. Confira antes de salvar."))}</small>
                </label>
                <label>"Transcrição revisada"<textarea name="transcription" rows="10" required
                    prop:value=move || text.get() on:input=move |event| text.set(event_target_value(&event))></textarea></label>
                <div class="actions"><button class="button primary" type="submit" disabled=move || visit.busy.get() || clean()>
                    "Confirmar nome e salvar"
                </button>
                {data.pet_name.as_ref().map(|_| view! {
                    <span class="save-state" role="status">{move || if clean() { "Versão salva" } else { "Alterações por salvar" }}</span>
                })}
                </div>
            </form>
            <details><summary>"Ver transcrição original"</summary><p class="transcript">{original}</p></details>
        </section>
        {data.pet_name.map(|pet_name| view! {
            <Show when=clean>
                <Share visit id=data.id.clone() pet_name=pet_name.clone() revision shared_with=data.shared_with.clone()/>
            </Show>
        })}
    }
}

#[component]
fn Share(
    visit: Visit,
    id: String,
    pet_name: String,
    revision: i32,
    shared_with: Vec<Recipient>,
) -> impl IntoView {
    let recipients = RwSignal::new(Vec::<Recipient>::new());
    let pets = RwSignal::new(Vec::<Pet>::new());
    let tutor = RwSignal::new(String::new());
    let pet = RwSignal::new(String::new());
    let pets_loading = RwSignal::new(false);
    let confirmation = RwSignal::new(false);
    let invite = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let id = StoredValue::new(id);
    let pet_name = StoredValue::new(pet_name);
    let delivered = RwSignal::new(shared_with);
    let invite_recipient = RwSignal::new(String::new());

    spawn_local(async move {
        match get("/api/recipients").await {
            Ok(data) => recipients.set(data),
            Err(error) => message.set(error),
        }
    });

    view! {
        <section class="card share-card">
            <h2>"Compartilhar com o tutor"</h2>
            <p>"Pet confirmado: "<strong>{pet_name.get_value()}</strong></p>
            <Show when=move || !delivered.get().is_empty()>
                <p class="shared-note" role="status">{move || {
                    let names = delivered.get().into_iter().map(|person| person.name).collect::<Vec<_>>().join(", ");
                    format!("Versão compartilhada com {names}.")
                }}</p>
            </Show>
            <div class="fields">
                <label>"Tutor destinatário"
                    <select prop:value=move || tutor.get() disabled=move || visit.busy.get()
                        on:change=move |event| {
                            let selected = event_target_value(&event);
                            tutor.set(selected.clone());
                            pet.set(String::new());
                            pets.set(vec![]);
                            confirmation.set(false);
                            invite.set(String::new());
                            message.set(String::new());
                            pets_loading.set(!selected.is_empty());
                            if !selected.is_empty() {
                                spawn_local(async move {
                                    let result = get::<Vec<Pet>>(&format!("/api/recipients/{selected}/pets")).await;
                                    if tutor.get_untracked() == selected {
                                        pets_loading.set(false);
                                        match result {
                                            Ok(data) => {
                                                let name = pet_name.get_value().to_lowercase();
                                                pets.set(data.into_iter().filter(|animal| animal.name.to_lowercase() == name).collect());
                                            }
                                            Err(error) => message.set(error),
                                        }
                                    }
                                });
                            }
                        }>
                        <option value="">"Selecione o tutor"</option>
                        {move || recipients.get().into_iter().map(|person| view! {
                            <option value=person.id>{format!("{} · {}", person.name, person.email)}</option>
                        }).collect_view()}
                    </select>
                </label>
                <Show when=move || !pets.get().is_empty()>
                    <label>"Histórico do pet"
                        <select prop:value=move || pet.get() disabled=move || visit.busy.get()
                            on:change=move |event| { pet.set(event_target_value(&event)); confirmation.set(false); }>
                            <option value="">"Selecione o pet"</option>
                            <option value="new">"Cadastrar novo pet"</option>
                            {move || pets.get().into_iter().map(|animal| view! { <option value=animal.id>{animal.name}</option> }).collect_view()}
                        </select>
                    </label>
                </Show>
                <Alert message/>
                <div class="actions">
                    <button class="button secondary"
                        disabled=move || visit.busy.get() || tutor.get().is_empty() || pets_loading.get() || (!pets.get().is_empty() && pet.get().is_empty())
                        on:click=move |_| confirmation.set(true)>"Revisar destinatário"</button>
                </div>
                <Show when=move || confirmation.get()>
                    <div class="confirm-share">
                        <p>{move || {
                            let tutor = tutor.get();
                            let person = recipients.get().into_iter().find(|person| person.id == tutor);
                            person.map_or_else(String::new, |person| format!(
                                "Compartilhar o atendimento de {} com {} ({})?", pet_name.get_value(), person.name, person.email
                            ))
                        }}</p>
                        <div class="actions">
                            <button class="button primary" disabled=move || visit.busy.get()
                                on:click=move |_| {
                                    if visit.busy.get_untracked() { return; }
                                    let tutor_id = tutor.get_untracked();
                                    let Some(person) = recipients.get_untracked().into_iter().find(|person| person.id == tutor_id) else { return; };
                                    let pet_id = pet.get_untracked();
                                    let input = ShareRequest { tutor_id, pet_id: (!pet_id.is_empty() && pet_id != "new").then_some(pet_id),
                                        pet_name: pet_name.get_value(), revision };
                                    let id = id.get_value();
                                    visit.busy.set(true);
                                    message.set(String::new());
                                    spawn_local(async move {
                                        let result = async {
                                            let shared: Shared = read(write(Method::POST, &format!("/api/consultations/{id}/shares"), &input).await?).await?;
                                            invite_recipient.set(person.name.clone());
                                            delivered.update(|people| {
                                                if !people.iter().any(|existing| existing.id == person.id) { people.push(person); }
                                            });
                                            invite.set(shared.invite_url);
                                            confirmation.set(false);
                                            Ok::<(), String>(())
                                        }.await;
                                        visit.busy.set(false);
                                        message.set(result.err().unwrap_or_default());
                                    });
                                }>"Confirmar compartilhamento"</button>
                            <button class="button secondary" disabled=move || visit.busy.get()
                                on:click=move |_| confirmation.set(false)>"Cancelar"</button>
                        </div>
                    </div>
                </Show>
                <Show when=move || !invite.get().is_empty()>
                    <div class="invite-box">
                        <strong>{move || format!("Convite de {}", invite_recipient.get())}</strong>
                        <p>"Copie o link para enviar ao tutor. O convite vale por 48 horas e pode ser usado uma vez."</p>
                        <input readonly aria-label="Link do convite" prop:value=move || invite.get()
                            on:focus=move |event| {
                                if let Some(input) = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok()) { input.select(); }
                            }/>
                    </div>
                </Show>
            </div>
        </section>
    }
}
