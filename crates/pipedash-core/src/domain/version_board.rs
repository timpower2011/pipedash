use chrono::{
    DateTime,
    Utc,
};
use serde::{
    Deserialize,
    Serialize,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionQuery {
    pub search: Option<String>,
    pub environment: Option<String>,
    pub only_different: bool,
    pub show_empty: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionBoard {
    pub environments: Vec<String>,
    pub all_environments: Vec<String>,
    pub services: Vec<ServiceVersions>,
    pub total: usize,
    pub without_images: usize,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceVersions {
    pub service: String,
    pub differs: bool,
    pub cells: Vec<VersionCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionCell {
    pub environment: String,
    pub apps: Vec<AppVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppVersion {
    pub pipeline_id: String,
    pub name: String,
    pub main: Vec<ImageVersion>,
    pub others: Vec<ImageVersion>,
    pub multiple_versions: bool,
    pub sync_status: Option<String>,
    pub health_status: Option<String>,
    pub last_sync_time: Option<String>,
    pub revision: Option<String>,
    pub namespace: Option<String>,
    pub cluster: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageVersion {
    pub image: String,
    pub short_tag: String,
}
