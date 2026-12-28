mod graph;
mod hybrid;
mod library;
mod model;
mod recommender;
mod semantic;
mod view;

use anyhow::{Context, Result, anyhow};
use axum::body::Bytes;
use axum::extract::{Multipart, Path as AxumPath, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use clap::Parser;
use model::{Filters, Library, Preferences, TierSnapshot};
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path as FilePath, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Debug, Parser)]
#[command(name = "roguelite-next-run", version, about)]
struct Cli {
    /// Interface to bind. Keep the default for a private local-only service.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// Local HTTP port.
    #[arg(long, default_value_t = 8787)]
    port: u16,
    /// Use a different Steam library CSV for this launch.
    #[arg(long, value_name = "PATH")]
    csv: Option<PathBuf>,
    /// Persistent data directory.
    #[arg(long, value_name = "PATH")]
    data_dir: Option<PathBuf>,
    /// Open the site in your default browser after binding.
    #[arg(long)]
    open: bool,
}

#[derive(Clone)]
struct AppState {
    inner: Arc<AppInner>,
}

struct AppInner {
    library: RwLock<Library>,
    preferences: RwLock<Preferences>,
    tiers: RwLock<TierSnapshot>,
    data_dir: PathBuf,
    static_dir: PathBuf,
}

impl AppState {
    fn new(
        library: Library,
        preferences: Preferences,
        tiers: TierSnapshot,
        data_dir: PathBuf,
    ) -> Self {
        let adjacent_static = data_dir.parent().unwrap_or(&data_dir).join("static");
        let static_dir = if adjacent_static.exists() {
            adjacent_static
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static")
        };
        Self {
            inner: Arc::new(AppInner {
                library: RwLock::new(library),
                preferences: RwLock::new(preferences),
                tiers: RwLock::new(tiers),
                data_dir,
                static_dir,
            }),
        }
    }

    fn library(&self) -> Library {
        self.inner.library.read().expect("library lock").clone()
    }

    fn preferences(&self) -> Preferences {
        self.inner
            .preferences
            .read()
            .expect("preferences lock")
            .clone()
    }

    fn tiers(&self) -> TierSnapshot {
        self.inner.tiers.read().expect("tiers lock").clone()
    }

    fn save_preferences(&self) -> Result<()> {
        let preferences = self.preferences();
        let destination = self.inner.data_dir.join("state.json");
        let temporary = self.inner.data_dir.join("state.json.tmp");
        let json = serde_json::to_vec_pretty(&preferences)?;
        fs::write(&temporary, json)?;
        fs::rename(temporary, destination)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct ReturnTo {
    return_to: Option<String>,
}

struct AppError {
    status: StatusCode,
    error: anyhow::Error,
}

impl AppError {
    fn internal(error: impl Into<anyhow::Error>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            error: error.into(),
        }
    }

    fn bad_request(error: impl Into<anyhow::Error>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            error: error.into(),
        }
    }

    fn not_found(message: &str) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            error: anyhow!(message.to_owned()),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status;
        let markup = view::error_page(&self.error.to_string(), None);
        (status, Html(markup.into_string())).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(error: anyhow::Error) -> Self {
        Self::internal(error)
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::internal(error)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let data_dir = cli
        .data_dir
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"));
    fs::create_dir_all(&data_dir)
        .with_context(|| format!("Could not create {}", data_dir.display()))?;
    let library = library::load(&data_dir, cli.csv.as_deref())?;
    let preferences = load_preferences(&data_dir)?;
    let tiers = load_tiers(&data_dir)?;
    let state = AppState::new(library, preferences, tiers, data_dir);

    let app = Router::new()
        .route("/", get(home))
        .route("/game/{id}", get(game_detail))
        .route("/shortlist/{id}", post(toggle_shortlist))
        .route("/dismiss/{id}", post(toggle_dismissed))
        .route("/complete/{id}", post(toggle_completed))
        .route("/restore", post(restore_dismissed))
        .route("/restore-completed", post(restore_completed))
        .route("/refresh", post(refresh_csv))
        .route("/cover/{filename}", get(cover))
        .route("/tier-list", get(tier_list))
        .route("/style.css", get(stylesheet))
        .route("/app.js", get(javascript))
        .route("/favicon.svg", get(favicon))
        .route("/font/{filename}", get(font))
        .route("/api/recommendations", get(recommendations_json))
        .route("/api/tiers", post(update_tiers))
        .route("/api/health", get(health))
        .fallback(not_found)
        .with_state(state);

    let address: SocketAddr = format!("{}:{}", cli.host, cli.port)
        .parse()
        .context("The host and port do not form a valid socket address")?;
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("Could not bind http://{address}"))?;
    let url = format!("http://{address}");
    println!("Roguelite Next Run is ready at {url}");
    println!("Tier list: {url}/tier-list");
    println!("Press Ctrl+C to stop the local server.");

    if cli.open {
        if let Err(error) = std::process::Command::new("xdg-open").arg(&url).spawn() {
            eprintln!("Could not open a browser automatically: {error}");
        }
    }

    axum::serve(listener, app).await?;
    Ok(())
}

fn load_preferences(data_dir: &FilePath) -> Result<Preferences> {
    let path = data_dir.join("state.json");
    if !path.exists() {
        return Ok(Preferences::default());
    }
    let bytes = fs::read(&path)
        .with_context(|| format!("Could not read saved preferences at {}", path.display()))?;
    serde_json::from_slice(&bytes)
        .with_context(|| format!("Saved preferences at {} are invalid", path.display()))
}

fn load_tiers(data_dir: &FilePath) -> Result<TierSnapshot> {
    let path = data_dir.join("tiers.json");
    let bytes = if path.exists() {
        fs::read(&path).with_context(|| format!("Could not read tiers at {}", path.display()))?
    } else {
        include_bytes!("../data/demo-tiers.json").to_vec()
    };
    let snapshot: TierSnapshot = serde_json::from_slice(&bytes).context("Invalid tier snapshot")?;
    validate_tiers(&snapshot)?;
    Ok(snapshot)
}

fn validate_tiers(snapshot: &TierSnapshot) -> Result<()> {
    if snapshot.version != 1 || snapshot.tiers.is_empty() || snapshot.tiers.len() > 30 {
        return Err(anyhow!(
            "The tier snapshot must contain between 1 and 30 tiers."
        ));
    }
    let mut used = std::collections::BTreeSet::new();
    for tier in &snapshot.tiers {
        if tier.name.trim().is_empty()
            || tier.name.len() > 30
            || !tier.color.starts_with('#')
            || tier.color.len() != 7
            || tier.games.len() > 500
        {
            return Err(anyhow!("The tier snapshot contains an invalid tier."));
        }
        for id in &tier.games {
            if id.is_empty() || id.len() > 80 || !used.insert(id) {
                return Err(anyhow!(
                    "The tier snapshot contains invalid or duplicate game IDs."
                ));
            }
        }
    }
    Ok(())
}

async fn home(
    State(state): State<AppState>,
    Query(filters): Query<Filters>,
) -> Result<Response, AppError> {
    let filters = filters.sanitised();
    let library = state.library();
    let preferences = state.preferences();
    let tiers = state.tiers();
    let recommendations =
        recommender::recommend(&library.games, &preferences, &filters.base(), &tiers);
    let visible = recommender::filter_library(recommendations.clone(), &preferences, &filters);
    let profile = recommender::profile(&library.games, &tiers);
    let contrast = recommender::contrast(&library.games, &preferences, &filters, &tiers);
    let markup = view::home(
        &library,
        &preferences,
        &filters,
        &recommendations,
        &visible,
        &profile,
        contrast.as_ref(),
    );
    Ok(Html(markup.into_string()).into_response())
}

async fn game_detail(
    AxumPath(id): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    let library = state.library();
    if !library.games.iter().any(|game| game.id == id) {
        return Err(AppError::not_found(
            "That game is not in the roguelite catalogue.",
        ));
    }
    let preferences = state.preferences();
    // Details remain accessible for dismissed and completed games, so either action can be undone.
    let scoring_preferences = Preferences {
        shortlist: preferences.shortlist.clone(),
        dismissed: Default::default(),
        completed: Default::default(),
    };
    let recommendations = recommender::recommend(
        &library.games,
        &scoring_preferences,
        &Filters::default(),
        &state.tiers(),
    );
    let recommendation = recommendations
        .into_iter()
        .find(|recommendation| recommendation.game.id == id)
        .ok_or_else(|| {
            AppError::not_found("Only games below ten hours have recommendation details.")
        })?;
    Ok(Html(view::detail(&recommendation, &preferences, &library).into_string()).into_response())
}

async fn toggle_shortlist(
    AxumPath(id): AxumPath<String>,
    State(state): State<AppState>,
    Form(form): Form<ReturnTo>,
) -> Result<Response, AppError> {
    ensure_game_exists(&state, &id)?;
    {
        let mut preferences = state.inner.preferences.write().expect("preferences lock");
        if !preferences.shortlist.remove(&id) {
            preferences.shortlist.insert(id);
        }
    }
    state.save_preferences()?;
    Ok(Redirect::to(&safe_return(form.return_to)).into_response())
}

async fn toggle_dismissed(
    AxumPath(id): AxumPath<String>,
    State(state): State<AppState>,
    Form(form): Form<ReturnTo>,
) -> Result<Response, AppError> {
    ensure_game_exists(&state, &id)?;
    {
        let mut preferences = state.inner.preferences.write().expect("preferences lock");
        if !preferences.dismissed.remove(&id) {
            preferences.dismissed.insert(id.clone());
            preferences.shortlist.remove(&id);
        }
    }
    state.save_preferences()?;
    Ok(Redirect::to(&safe_return(form.return_to)).into_response())
}

async fn toggle_completed(
    AxumPath(id): AxumPath<String>,
    State(state): State<AppState>,
    Form(form): Form<ReturnTo>,
) -> Result<Response, AppError> {
    ensure_game_exists(&state, &id)?;
    {
        let mut preferences = state.inner.preferences.write().expect("preferences lock");
        if !preferences.completed.remove(&id) {
            preferences.completed.insert(id.clone());
            preferences.shortlist.remove(&id);
        }
    }
    state.save_preferences()?;
    Ok(Redirect::to(&safe_return(form.return_to)).into_response())
}

async fn restore_dismissed(
    State(state): State<AppState>,
    Form(form): Form<ReturnTo>,
) -> Result<Response, AppError> {
    state
        .inner
        .preferences
        .write()
        .expect("preferences lock")
        .dismissed
        .clear();
    state.save_preferences()?;
    Ok(Redirect::to(&safe_return(form.return_to)).into_response())
}

async fn restore_completed(
    State(state): State<AppState>,
    Form(form): Form<ReturnTo>,
) -> Result<Response, AppError> {
    state
        .inner
        .preferences
        .write()
        .expect("preferences lock")
        .completed
        .clear();
    state.save_preferences()?;
    Ok(Redirect::to(&safe_return(form.return_to)).into_response())
}

fn ensure_game_exists(state: &AppState, id: &str) -> Result<(), AppError> {
    if state.library().games.iter().any(|game| game.id == id) {
        Ok(())
    } else {
        Err(AppError::not_found("That game is not in the catalogue."))
    }
}

fn safe_return(value: Option<String>) -> String {
    match value.as_deref() {
        Some(path) if path.starts_with('/') && !path.starts_with("//") => path.to_owned(),
        _ => "/".to_owned(),
    }
}

async fn refresh_csv(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let mut upload: Option<Bytes> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::bad_request(anyhow!(error.to_string())))?
    {
        if field.name() == Some("csv") {
            let bytes = field
                .bytes()
                .await
                .map_err(|error| AppError::bad_request(anyhow!(error.to_string())))?;
            upload = Some(bytes);
            break;
        }
    }
    let bytes = upload
        .ok_or_else(|| AppError::bad_request(anyhow!("Choose a Steam library CSV first.")))?;
    if bytes.is_empty() || bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::bad_request(anyhow!(
            "The CSV must be between 1 byte and 10 MiB."
        )));
    }
    let updated =
        library::from_bytes(&bytes, "browser CSV refresh").map_err(AppError::bad_request)?;
    let destination = state.inner.data_dir.join("steam-library.csv");
    let temporary = state.inner.data_dir.join("steam-library.csv.tmp");
    fs::write(&temporary, &bytes)?;
    fs::rename(temporary, destination)?;
    *state.inner.library.write().expect("library lock") = updated;
    Ok(Redirect::to("/").into_response())
}

async fn recommendations_json(
    State(state): State<AppState>,
    Query(filters): Query<Filters>,
) -> Result<Response, AppError> {
    let filters = filters.sanitised();
    let library = state.library();
    let preferences = state.preferences();
    let tiers = state.tiers();
    let recommendations =
        recommender::recommend(&library.games, &preferences, &filters.base(), &tiers);
    let results = recommender::filter_library(recommendations, &preferences, &filters);
    Ok(Json(json!({
        "library": library.label,
        "filters": filters,
        "count": results.len(),
        "recommendations": results,
    }))
    .into_response())
}

async fn health(State(state): State<AppState>) -> Response {
    let library = state.library();
    Json(json!({
        "status": "ok",
        "engine": "rust",
        "version": env!("CARGO_PKG_VERSION"),
        "catalogue_games": library.games.len(),
        "steam_entries": library.entries,
        "ranked_games": state.tiers().tiers.iter().map(|tier| tier.games.len()).sum::<usize>(),
        "recommendation_basis": "tier_list",
    }))
    .into_response()
}

async fn update_tiers(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    if body.is_empty() || body.len() > 2 * 1024 * 1024 {
        return Err(AppError::bad_request(anyhow!(
            "Invalid tier snapshot size."
        )));
    }
    let snapshot: TierSnapshot = serde_json::from_slice(&body)
        .map_err(|error| AppError::bad_request(anyhow!("Invalid tier JSON: {error}")))?;
    validate_tiers(&snapshot).map_err(AppError::bad_request)?;
    let destination = state.inner.data_dir.join("tiers.json");
    let temporary = state.inner.data_dir.join("tiers.json.tmp");
    let json = serde_json::to_vec_pretty(&snapshot).map_err(|error| anyhow!(error))?;
    fs::write(&temporary, json)?;
    fs::rename(temporary, destination)?;
    let ranked = snapshot
        .tiers
        .iter()
        .map(|tier| tier.games.len())
        .sum::<usize>();
    *state.inner.tiers.write().expect("tiers lock") = snapshot;
    Ok(Json(json!({"status":"ok","ranked_games":ranked})).into_response())
}

async fn cover(
    AxumPath(filename): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    if filename.len() > 30
        || !filename.ends_with(".jpg")
        || !filename[..filename.len() - 4]
            .chars()
            .all(|c| c.is_ascii_digit())
    {
        return Err(AppError::not_found("Artwork not found."));
    }
    let path = state.inner.static_dir.join("covers").join(filename);
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| AppError::not_found("Artwork not found."))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

async fn font(
    AxumPath(filename): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    if !["inter.woff2", "jersey.woff2"].contains(&filename.as_str()) {
        return Err(AppError::not_found("Font not found."));
    }
    let bytes = tokio::fs::read(state.inner.static_dir.join("fonts").join(filename))
        .await
        .map_err(|_| AppError::not_found("Font not found."))?;
    Ok((
        [
            (header::CONTENT_TYPE, "font/woff2"),
            (header::CACHE_CONTROL, "public, max-age=604800"),
        ],
        bytes,
    )
        .into_response())
}

async fn tier_list() -> Result<Response, AppError> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let adjacent = root
        .parent()
        .unwrap_or_else(|| FilePath::new("."))
        .join("Roguelite-Tier-List.html");
    let bundled = root.join("standalone/Roguelite-Tier-List.html");
    let path = std::env::var_os("ROGUELITE_TIER_LIST")
        .map(PathBuf::from)
        .unwrap_or_else(|| if adjacent.exists() { adjacent } else { bundled });
    let html = tokio::fs::read_to_string(&path)
        .await
        .with_context(|| format!("Could not read the main tier list at {}", path.display()))?;
    let html = html.replacen(
        "<head>",
        "<head>\n<meta name=\"roguelite-local\" content=\"1\">",
        1,
    );
    Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response())
}

async fn stylesheet() -> Response {
    static_response(
        "text/css; charset=utf-8",
        concat!(
            include_str!("../static/style.css"),
            "\n",
            include_str!("../web/online.css")
        ),
    )
}

async fn javascript() -> Response {
    static_response(
        "text/javascript; charset=utf-8",
        include_str!("../static/app.js"),
    )
}

async fn favicon() -> Response {
    static_response("image/svg+xml", include_str!("../static/favicon.svg"))
}

fn static_response(content_type: &'static str, body: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

async fn not_found() -> Result<Response, AppError> {
    Err(AppError::not_found("That page does not exist."))
}

#[cfg(test)]
mod tests {
    use super::safe_return;

    #[test]
    fn return_targets_stay_local() {
        assert_eq!(
            safe_return(Some("/?mood=action".to_owned())),
            "/?mood=action"
        );
        assert_eq!(safe_return(Some("https://example.com".to_owned())), "/");
        assert_eq!(safe_return(Some("//example.com".to_owned())), "/");
        assert_eq!(safe_return(None), "/");
    }
}
