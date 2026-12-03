use serde::{Deserialize, Serialize};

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
pub struct ApiMessage {
    pub error: String,
}
