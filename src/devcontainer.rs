use crate::backend::{Backend, BackendError};
use serde_json::Value;
use std::path::{Path, PathBuf};

const DEVCONTAINER_PATHS: &[&str] = &[".devcontainer/devcontainer.json", ".devcontainer.json"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DevContainerConfig {
    pub path: PathBuf,
    pub name: Option<String>,
    pub image: Option<String>,
    pub dockerfile: Option<String>,
    pub docker_compose_files: Vec<String>,
    pub service: Option<String>,
    pub workspace_folder: Option<String>,
    pub forward_ports: Vec<String>,
    pub features: Vec<String>,
    pub post_create_command: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DevContainerState {
    pub config: Option<DevContainerConfig>,
    pub checked: bool,
}

pub fn discover_devcontainer_config(
    backend: &dyn Backend,
) -> Result<Option<DevContainerConfig>, String> {
    for candidate in DEVCONTAINER_PATHS {
        let rel = Path::new(candidate);
        match backend.read_file(rel, 128 * 1024) {
            Ok(bytes) => return parse_devcontainer_config(rel.to_path_buf(), &bytes).map(Some),
            Err(BackendError::NotFound) => continue,
            Err(error) => return Err(format!("read {}: {error}", rel.display())),
        }
    }
    Ok(None)
}

pub fn parse_devcontainer_config(
    path: PathBuf,
    bytes: &[u8],
) -> Result<DevContainerConfig, String> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| format!("parse JSON: {error}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "devcontainer.json root must be an object".to_string())?;

    let mut features = object
        .get("features")
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    features.sort();

    Ok(DevContainerConfig {
        path,
        name: string_field(object.get("name")),
        image: string_field(object.get("image")),
        dockerfile: string_field(object.get("dockerFile"))
            .or_else(|| string_field(object.get("dockerfile"))),
        docker_compose_files: string_or_array_field(object.get("dockerComposeFile")),
        service: string_field(object.get("service")),
        workspace_folder: string_field(object.get("workspaceFolder")),
        forward_ports: array_values(object.get("forwardPorts")),
        features,
        post_create_command: command_summary(object.get("postCreateCommand")),
    })
}

fn string_field(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

fn string_or_array_field(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn array_values(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items.iter().map(short_value).collect(),
        _ => Vec::new(),
    }
}

fn command_summary(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Array(items)) => Some(
            items
                .iter()
                .map(short_value)
                .collect::<Vec<_>>()
                .join(" && "),
        ),
        Some(Value::Object(_)) => Some("configured".to_string()),
        _ => None,
    }
}

fn short_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => value.to_string(),
    }
}
