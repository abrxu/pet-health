use serde::{Deserialize, Serialize};

pub const NOTICE_VERSION: &str = "demo-pt-BR-v1";
pub const NOTICE: &str = "Você autoriza a gravação desta consulta e o processamento do áudio pela OpenAI para gerar a transcrição do atendimento do seu pet? O veterinário poderá revisar a transcrição e compartilhá-la com você. Se preferir, a consulta segue sem gravação.";
pub const OPENAI_AUDIO_LIMIT: usize = 25_000_000;
pub const UPLOAD_LIMIT: usize = 100_000_000;
pub const MAX_TRANSCRIPT: usize = 150_000;

pub fn audio_format(content_type: &str) -> Option<(&'static str, &'static str)> {
    match content_type.split(';').next()?.trim() {
        "audio/webm" | "video/webm" => Some(("audio/webm", "webm")),
        "audio/ogg" | "application/ogg" => Some(("audio/ogg", "ogg")),
        "audio/mp4" | "video/mp4" | "audio/x-m4a" | "audio/m4a" => Some(("audio/mp4", "m4a")),
        "audio/mpeg" | "audio/mp3" => Some(("audio/mpeg", "mp3")),
        "audio/wav" | "audio/x-wav" | "audio/wave" => Some(("audio/wav", "wav")),
        "audio/flac" | "audio/x-flac" => Some(("audio/flac", "flac")),
        _ => None,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clinic {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub role: String,
    pub clinic: Option<Clinic>,
    pub clinics: Vec<Clinic>,
}

#[derive(Serialize, Deserialize)]
pub struct Login {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct ClinicSelection {
    pub clinic_id: String,
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub demo: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Consent {
    pub authorized: bool,
    pub notice_version: String,
}

#[derive(Serialize, Deserialize)]
pub struct Created {
    pub id: String,
    pub upload_url: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Refused,
    AwaitingAudio,
    Uploaded,
    Queued,
    Processing,
    Failed,
    Ready,
    Reviewed,
    Shared,
}

impl Status {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Refused => "Sem gravação",
            Self::AwaitingAudio => "Aguardando áudio",
            Self::Uploaded => "Áudio recebido",
            Self::Queued => "Na fila",
            Self::Processing => "Transcrevendo",
            Self::Failed => "Falha na transcrição",
            Self::Ready => "Aguardando revisão",
            Self::Reviewed => "Revisada",
            Self::Shared => "Compartilhada",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Consultation {
    pub id: String,
    pub status: Status,
    pub consent_at: String,
    pub pet_name: Option<String>,
    pub suggested_name: Option<String>,
    pub original_text: Option<String>,
    pub reviewed_text: Option<String>,
    pub revision: i32,
    pub shared_with: Vec<Recipient>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConsultationSummary {
    pub id: String,
    pub status: Status,
    pub consent_at: String,
    pub pet_name: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Review {
    pub pet_name: String,
    pub reviewed_text: String,
    pub revision: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipient {
    pub id: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pet {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct ShareRequest {
    pub tutor_id: String,
    pub pet_id: Option<String>,
    pub pet_name: String,
    pub revision: i32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Shared {
    pub invite_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub pet_id: String,
    pub pet_name: String,
    pub clinic: String,
    pub shared_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SharedConsultation {
    pub summary: HistoryItem,
    pub reviewed_text: String,
}

#[derive(Serialize, Deserialize)]
pub struct Invite {
    pub token: String,
}

#[derive(Serialize, Deserialize)]
pub struct Redeemed {
    pub share_id: String,
}

#[derive(Serialize, Deserialize)]
pub struct ApiMessage {
    pub error: String,
}
