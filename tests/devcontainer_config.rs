use reef::app::{App, Tab};
use reef::backend::LocalBackend;
use reef::devcontainer::parse_devcontainer_config;
use reef::ui::theme::Theme;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use test_support::HomeGuard;

fn write_file(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, contents).unwrap();
}

fn wait_for_devcontainer(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        app.tick();
        if app.devcontainer.checked && !app.devcontainer_load.loading {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for devcontainer discovery");
}

#[test]
fn parses_devcontainer_core_fields() {
    let config = parse_devcontainer_config(
        PathBuf::from(".devcontainer/devcontainer.json"),
        br#"{
            "name": "Reef Dev",
            "image": "mcr.microsoft.com/devcontainers/rust:1",
            "dockerComposeFile": ["docker-compose.yml", "docker-compose.dev.yml"],
            "service": "app",
            "workspaceFolder": "/workspace/reef",
            "forwardPorts": [3000, "127.0.0.1:5432"],
            "features": {
                "ghcr.io/devcontainers/features/docker-in-docker:2": {},
                "ghcr.io/devcontainers/features/node:1": {}
            },
            "postCreateCommand": "cargo fetch"
        }"#,
    )
    .unwrap();

    assert_eq!(config.name.as_deref(), Some("Reef Dev"));
    assert_eq!(
        config.image.as_deref(),
        Some("mcr.microsoft.com/devcontainers/rust:1")
    );
    assert_eq!(
        config.docker_compose_files,
        vec!["docker-compose.yml", "docker-compose.dev.yml"]
    );
    assert_eq!(config.service.as_deref(), Some("app"));
    assert_eq!(config.workspace_folder.as_deref(), Some("/workspace/reef"));
    assert_eq!(config.forward_ports, vec!["3000", "127.0.0.1:5432"]);
    assert_eq!(
        config.features,
        vec![
            "ghcr.io/devcontainers/features/docker-in-docker:2",
            "ghcr.io/devcontainers/features/node:1"
        ]
    );
    assert_eq!(config.post_create_command.as_deref(), Some("cargo fetch"));
}

#[test]
fn containers_tab_discovers_workspace_devcontainer_json() {
    let tmp = TempDir::new().unwrap();
    let _home = HomeGuard::enter(tmp.path());
    write_file(
        &tmp.path().join(".devcontainer/devcontainer.json"),
        r#"{
            "name": "Reef Dev",
            "dockerFile": "Dockerfile",
            "forwardPorts": [8080]
        }"#,
    );

    let backend = Arc::new(LocalBackend::open_at(tmp.path().to_path_buf()));
    let mut app = App::new_with_backend(Theme::dark(), backend, None);
    app.set_active_tab(Tab::Containers);

    wait_for_devcontainer(&mut app);

    let config = app.devcontainer.config.as_ref().unwrap();
    assert_eq!(
        config.path,
        PathBuf::from(".devcontainer/devcontainer.json")
    );
    assert_eq!(config.name.as_deref(), Some("Reef Dev"));
    assert_eq!(config.dockerfile.as_deref(), Some("Dockerfile"));
    assert_eq!(config.forward_ports, vec!["8080"]);
}
