mod recording;
mod tutor;
mod vet;

use gloo_net::http::{Method, Request, RequestBuilder, Response};
use leptos::prelude::*;
use pethealth_common::{Account, ApiMessage, Config, Login, Status};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

type Result<T> = std::result::Result<T, String>;

const OFFLINE: &str = "Não foi possível conectar. Confira sua conexão e tente novamente.";

#[wasm_bindgen(start)]
pub fn start() {
    mount_to_body(App);
}

fn window() -> web_sys::Window {
    web_sys::window().expect("browser window")
}

fn go(path: &str) {
    let _ = window().location().set_href(path);
}

async fn check(response: Response) -> Result<Response> {
    if response.ok() {
        return Ok(response);
    }
    let status = response.status();
    let message = response
        .json::<ApiMessage>()
        .await
        .ok()
        .map(|data| data.error);
    Err(message.unwrap_or_else(|| match status {
        413 => "O áudio excede o limite de 100 MB.".into(),
        _ => "Não foi possível concluir. Tente novamente.".into(),
    }))
}

async fn get<T: DeserializeOwned>(path: &str) -> Result<T> {
    let response = Request::get(path)
        .send()
        .await
        .map_err(|_| OFFLINE.to_owned())?;
    read(check(response).await?).await
}

async fn read<T: DeserializeOwned>(response: Response) -> Result<T> {
    response
        .json()
        .await
        .map_err(|_| "Não foi possível ler a resposta.".to_owned())
}

async fn write<T: Serialize>(method: Method, path: &str, input: &T) -> Result<Response> {
    let request = RequestBuilder::new(path)
        .method(method)
        .header("x-pethealth-request", "1")
        .json(input)
        .map_err(|_| "Não foi possível preparar a solicitação.".to_owned())?;
    check(request.send().await.map_err(|_| OFFLINE.to_owned())?).await
}

fn short_date(date: &str) -> String {
    js_sys::Date::new(&JsValue::from_str(date))
        .to_locale_date_string("pt-BR", &JsValue::UNDEFINED)
        .into()
}

#[component]
fn Alert(message: RwSignal<String>) -> impl IntoView {
    view! { <Show when=move || !message.get().is_empty()>
        <p class="alert" role="alert">{move || message.get()}</p>
    </Show> }
}

#[component]
fn Brand() -> impl IntoView {
    view! {
        <a class="brand" href="/">
            <img src="/assets/paw-192.png" width="38" height="38" alt=""/>
            <span>"pethealth"<span class="brand-ai">".ai"</span></span>
        </a>
    }
}

#[component]
fn StatusChip(status: Status) -> impl IntoView {
    let variant = match status {
        Status::Ready | Status::Reviewed | Status::Shared => "chip success",
        Status::Failed => "chip danger",
        Status::Processing | Status::Queued => "chip active",
        _ => "chip",
    };
    view! { <span class=variant>{status.label()}</span> }
}

#[derive(Clone)]
enum Page {
    Home,
    Vet,
    Consultation(String),
    Tutor,
    Shared(String),
    Invite(String),
    Privacy,
}

impl Page {
    fn current() -> Self {
        let location = window().location();
        let path = location.pathname().unwrap_or_default();
        match path.trim_end_matches('/') {
            "/vet" => Self::Vet,
            "/tutor" => Self::Tutor,
            "/convite" => Self::Invite(
                location
                    .hash()
                    .unwrap_or_default()
                    .trim_start_matches('#')
                    .to_owned(),
            ),
            "/privacidade" => Self::Privacy,
            path => {
                if let Some(id) = path.strip_prefix("/tutor/atendimentos/") {
                    Self::Shared(id.to_owned())
                } else if let Some(id) = path.strip_prefix("/vet/") {
                    Self::Consultation(id.to_owned())
                } else {
                    Self::Home
                }
            }
        }
    }
}

#[component]
fn App() -> impl IntoView {
    let page = Page::current();
    let is_privacy = matches!(page, Page::Privacy);
    let account = RwSignal::new(None::<Account>);
    let loading = RwSignal::new(!is_privacy);
    let demo = RwSignal::new(false);
    let connectivity = RwSignal::new(String::new());

    if !is_privacy {
        spawn_local(async move {
            match Request::get("/api/session").send().await {
                Ok(response) if response.ok() => match read(response).await {
                    Ok(profile) => account.set(Some(profile)),
                    Err(error) => connectivity.set(error),
                },
                Ok(response) if response.status() == 401 => {}
                Ok(_) | Err(_) => connectivity.set(OFFLINE.into()),
            }
            loading.set(false);
            if let Ok(config) = get::<Config>("/api/config").await {
                demo.set(config.demo);
            }
        });
    }

    view! {
        {move || {
            let page = page.clone();
            if is_privacy {
                return view! { <Privacy/> }.into_any();
            }
            if loading.get() {
                return view! { <main class="centered" aria-live="polite">"Carregando pethealth.ai…"</main> }.into_any();
            }
            if let Some(profile) = account.get() {
                view! { <Workspace profile page demo/> }.into_any()
            } else {
                view! { <SignIn account demo connectivity/> }.into_any()
            }
        }}
    }
}

#[component]
fn SignIn(
    account: RwSignal<Option<Account>>,
    demo: RwSignal<bool>,
    connectivity: RwSignal<String>,
) -> impl IntoView {
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    view! {
        <main class="login-wrap">
            <div class="login-shell">
                <section class="login-intro">
                    <Brand/>
                    <div class="login-copy">
                        <p class="section-label">"Consultas veterinárias"</p>
                        <h1>"Consultas veterinárias em um só lugar."</h1>
                        <p>"Grave, revise e compartilhe a conversa com o tutor do pet."</p>
                    </div>
                    <div class="login-wave" aria-hidden="true"><Wave/></div>
                </section>
                <section class="login-card" aria-labelledby="login-title">
                    <h2 id="login-title">"Entrar na sua conta"</h2>
                    <form class="fields" on:submit=move |event| {
                        event.prevent_default();
                        if busy.get_untracked() { return; }
                        busy.set(true);
                        connectivity.set(String::new());
                        let input = Login { email: email.get_untracked(), password: password.get_untracked() };
                        spawn_local(async move {
                            let result = match write(Method::POST, "/api/session", &input).await {
                                Ok(response) => read(response).await,
                                Err(error) => Err(error),
                            };
                            busy.set(false);
                            match result {
                                Ok(profile) => { password.set(String::new()); account.set(Some(profile)); },
                                Err(error) => connectivity.set(error),
                            }
                        });
                    }>
                        <label>"E-mail"<input name="email" type="email" autocomplete="username"
                            placeholder="voce@exemplo.com" required prop:value=move || email.get()
                            on:input=move |event| email.set(event_target_value(&event)) /></label>
                        <label>"Senha"<input name="password" type="password" autocomplete="current-password"
                            required prop:value=move || password.get()
                            on:input=move |event| password.set(event_target_value(&event)) /></label>
                        <Alert message=connectivity/>
                        <button class="button primary" type="submit" disabled=move || busy.get()>"Entrar"</button>
                    </form>
                    <Show when=move || demo.get()>
                        <div class="demo-logins">
                            <p class="section-label">"Contas de demonstração"</p>
                            <div class="actions">
                                <button class="button quiet" type="button" on:click=move |_| {
                                    email.set("vet@demo.test".into()); password.set("pethealth-demo".into());
                                }>"Veterinária"</button>
                                <button class="button quiet" type="button" on:click=move |_| {
                                    email.set("tutor@demo.test".into()); password.set("pethealth-demo".into());
                                }>"Tutora"</button>
                            </div>
                        </div>
                    </Show>
                </section>
            </div>
            <a class="login-privacy" href="/privacidade">"Privacidade e seus dados"</a>
        </main>
    }
}

#[component]
fn Workspace(profile: Account, page: Page, demo: RwSignal<bool>) -> impl IntoView {
    let is_vet = profile.role == "vet";
    let profile_name = profile.name.clone();
    let clinic = profile.clinic.as_ref().map(|clinic| clinic.name.clone());
    let home = if is_vet { "/vet" } else { "/tutor/" };
    let title = if is_vet {
        "Atendimentos"
    } else {
        "Histórico dos meus pets"
    };
    let role = if is_vet {
        "Área veterinária"
    } else {
        "Área do tutor"
    };
    let error = RwSignal::new(String::new());

    let content = match (is_vet, page) {
        (true, Page::Vet | Page::Home) => view! { <vet::Dashboard profile=profile/> }.into_any(),
        (true, Page::Consultation(id)) => view! { <vet::ConsultationPage id demo/> }.into_any(),
        (false, Page::Tutor | Page::Home) => view! { <tutor::History/> }.into_any(),
        (false, Page::Shared(id)) => view! { <tutor::Detail id/> }.into_any(),
        (false, Page::Invite(token)) => view! { <tutor::AcceptInvite token/> }.into_any(),
        _ => view! {
            <section class="card empty">
                <h1>"Sua conta não tem acesso a esta página."</h1>
                <a class="button primary" href=home>{title}</a>
            </section>
        }
        .into_any(),
    };

    view! {
        <div class="workspace">
            <a class="skip-content" href="#conteudo">"Ir para o conteúdo"</a>
            <aside class="sidebar">
                <Brand/>
                <nav class="sidebar-nav" aria-label="Navegação principal">
                    <a class="nav-item" href=home><span class="nav-icon" aria-hidden="true"></span>{title}</a>
                </nav>
                <div class="sidebar-footer">
                    <strong>{profile_name}</strong>
                    <span>{clinic.unwrap_or_else(|| "Conta pessoal".into())}</span>
                    <button class="text-button" type="button" on:click=move |_| {
                        spawn_local(async move {
                            match write(Method::DELETE, "/api/session", &()).await {
                                Ok(_) => go("/"),
                                Err(message) => error.set(message),
                            }
                        });
                    }>"Sair da conta"</button>
                </div>
            </aside>
            <div class="workspace-body">
                <header class="topbar">
                    <a href=home>{role}</a>
                    <a href="/privacidade">"Privacidade"</a>
                </header>
                <main class="main" id="conteudo" tabindex="-1">
                    <Alert message=error/>
                    {content}
                </main>
            </div>
        </div>
    }
}

#[component]
fn Privacy() -> impl IntoView {
    view! {
        <main class="privacy-layout">
            <Brand/>
            <article class="card">
                <p class="section-label">"Aviso de demonstração"</p>
                <h1>"Privacidade e seus dados"</h1>
                <p>"Esta versão usa consultas e contas fictícias. Use apenas áudio simulado."</p>
                <dl class="details">
                    <dt>"Responsável pelo tratamento"</dt>
                    <dd>"A clínica responsável e seus dados de contato devem ser definidos antes do piloto."</dd>
                    <dt>"Finalidade e envio à OpenAI"</dt>
                    <dd>"Quando o transcritor OpenAI está habilitado, o worker envia o áudio autorizado à OpenAI para transcrever a conversa em português. O veterinário revisa o texto e escolhe se quer compartilhá-lo com um tutor."</dd>
                    <dt>"Retenção"</dt>
                    <dd>"A demonstração guarda os registros no PostgreSQL local até a limpeza do banco. A clínica precisa definir os prazos do áudio e do texto, incluindo o tratamento na OpenAI, antes de coletar dados reais."</dd>
                    <dt>"Revogação e direitos do titular"</dt>
                    <dd>"O canal de contato da clínica para revogar a autorização e exercer os direitos previstos na LGPD será definido antes do piloto."</dd>
                </dl>
                <a href="https://planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm">"Consultar a LGPD"</a>
            </article>
        </main>
    }
}

#[component]
fn Wave() -> impl IntoView {
    view! { <div class="wave" aria-hidden="true">
        <i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i>
        <i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i>
    </div> }
}
