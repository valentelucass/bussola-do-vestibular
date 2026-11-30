mod modules;

use std::{path::PathBuf, sync::Arc};

use axum::Router;
use tower_http::services::{ServeDir, ServeFile};

use modules::projetos::{self, repositories::SqliteProjectRepository};
use modules::vestibulares::{models::CatalogImport, repositories::SqliteExamRepository, routes};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let database = std::env::var_os("BUSSOLA_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("database/bussola.sqlite3"));

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [command, path] = args.as_slice()
        && command == "import"
    {
        let data: CatalogImport = serde_json::from_slice(&std::fs::read(path)?)?;
        SqliteExamRepository::open(&database)?.import(&data, false)?;
        println!(
            "Importado: {} ({} cadernos)",
            data.exam.name,
            data.papers.len()
        );
        return Ok(());
    }
    if !args.is_empty() {
        return Err("Uso: bussola-do-vestibular [import <arquivo.json>]".into());
    }

    let repo = Arc::new(SqliteExamRepository::open(&database)?);
    let catalog: Vec<CatalogImport> =
        serde_json::from_str(include_str!("../../database/catalogo.json"))?;
    for exam in &catalog {
        repo.import(exam, true)?;
    }
    repo.revise_catalog_topics()?;

    let frontend = std::env::var_os("BUSSOLA_FRONTEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("frontend/dist"));
    let projects = Arc::new(SqliteProjectRepository::open(&database)?);
    let api = projetos::routes(projects, repo.clone())?.merge(routes(repo));
    let app = Router::new().nest("/api", api).fallback_service(
        ServeDir::new(&frontend).not_found_service(ServeFile::new(frontend.join("index.html"))),
    );

    let address = std::env::var("BUSSOLA_BIND").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Bússola do Vestibular em http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
