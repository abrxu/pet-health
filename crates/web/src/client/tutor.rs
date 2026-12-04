use gloo_net::http::Method;
use leptos::prelude::*;
use pethealth_common::{HistoryItem, Invite, Redeemed, SharedConsultation};
use wasm_bindgen_futures::spawn_local;

use super::{Alert, get, read, short_date, write};

#[component]
pub fn History() -> impl IntoView {
    let history = RwSignal::new(None::<Vec<HistoryItem>>);
    let message = RwSignal::new(String::new());
    spawn_local(async move {
        match get("/api/tutor/consultations").await {
            Ok(rows) => history.set(Some(rows)),
            Err(error) => message.set(error),
        };
    });

    view! {
        <div class="page-heading">
            <div><h1>"Histórico dos meus pets"</h1>
                <p>"Consulte as transcrições que a clínica compartilhou com você."</p></div>
        </div>
        <Alert message/>
        {move || match history.get() {
            Some(rows) if rows.is_empty() => view! {
                <section class="card empty">
                    <h2>"Nenhum atendimento compartilhado"</h2>
                    <p>"As consultas aparecem aqui quando a clínica compartilha uma transcrição com você."</p>
                </section>
            }.into_any(),
            Some(rows) => {
                let mut grouped: Vec<Vec<HistoryItem>> = Vec::new();
                for item in rows {
                    if let Some(group) = grouped.iter_mut().find(|group| group[0].pet_id == item.pet_id) {
                        group.push(item);
                    } else {
                        grouped.push(vec![item]);
                    }
                }
                view! { <div class="history">
                    {grouped.into_iter().map(|group| {
                        let name = group[0].pet_name.clone();
                        let clinic = group[0].clinic.clone();
                        let initial = name.chars().next().unwrap_or_default().to_uppercase().to_string();
                        view! {
                            <section class="card pet-history">
                                <header class="pet-heading">
                                    <span class="pet-initial" aria-hidden="true">{initial}</span>
                                    <div><h2>{name}</h2><p>{clinic}</p></div>
                                </header>
                                <ul class="records">
                                    {group.into_iter().map(|item| view! {
                                        <li><a href=format!("/tutor/atendimentos/{}", item.id)>
                                            <span class="history-date"><small>"Compartilhado em"</small>
                                                <time datetime=item.shared_at.clone()>{short_date(&item.shared_at)}</time>
                                            </span>
                                            <span class="record-link">"Ler transcrição"</span>
                                        </a></li>
                                    }).collect_view()}
                                </ul>
                            </section>
                        }
                    }).collect_view()}
                </div> }.into_any()
            }
            None if message.get().is_empty() => view! { <p class="card" role="status">"Carregando histórico…"</p> }.into_any(),
            None => ().into_any(),
        }}
    }
}

#[component]
pub fn Detail(id: String) -> impl IntoView {
    let consultation = RwSignal::new(None::<SharedConsultation>);
    let message = RwSignal::new(String::new());
    spawn_local(async move {
        match get(&format!("/api/tutor/consultations/{id}")).await {
            Ok(data) => consultation.set(Some(data)),
            Err(error) => message.set(error),
        };
    });
    view! {
        <a class="breadcrumb tutor-back" href="/tutor/">"Voltar ao histórico"</a>
        <Alert message/>
        {move || match consultation.get() {
            Some(data) => view! {
                <div class="page-heading tutor-heading">
                    <div><h1>{data.summary.pet_name}</h1><p>{data.summary.clinic}</p></div>
                </div>
                <article class="card tutor-transcript">
                    <header class="transcript-heading">
                        <h2>"Transcrição da consulta"</h2>
                        <p>"Compartilhada em "<time datetime=data.summary.shared_at.clone()>{short_date(&data.summary.shared_at)}</time></p>
                    </header>
                    <p class="transcript">{data.reviewed_text}</p>
                </article>
            }.into_any(),
            None if message.get().is_empty() => view! { <p class="card" role="status">"Carregando atendimento…"</p> }.into_any(),
            None => ().into_any(),
        }}
    }
}

#[component]
pub fn AcceptInvite(token: String) -> impl IntoView {
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let valid = token.len() == 64;
    let token = StoredValue::new(token);
    view! {
        <section class="card invite-card">
            <h1>"Convite para um atendimento"</h1>
            <p>"Abra a consulta compartilhada com a sua conta."</p>
            <Alert message/>
            {if valid {
                view! { <button class="button primary" disabled=move || busy.get() on:click=move |_| {
                    busy.set(true);
                    message.set(String::new());
                    let input = Invite { token: token.get_value() };
                    spawn_local(async move {
                        let result = async {
                            let redeemed: Redeemed = read(write(Method::POST, "/api/tutor/invitations", &input).await?).await?;
                            Ok::<_, String>(redeemed)
                        }.await;
                        busy.set(false);
                        match result {
                            Ok(redeemed) => {
                                let path = format!("/tutor/atendimentos/{}", redeemed.share_id);
                                let _ = super::window().location().replace(&path);
                            }
                            Err(error) => message.set(error),
                        }
                    });
                }>"Abrir atendimento"</button> }.into_any()
            } else {
                view! { <p role="alert">"O link do convite está incompleto."</p> }.into_any()
            }}
            <a class="breadcrumb" href="/tutor/">"Ir para meu histórico"</a>
        </section>
    }
}
