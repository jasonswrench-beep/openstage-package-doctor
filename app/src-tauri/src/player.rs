// The test player's window. A course runs its own code, so it is kept away from Package Doctor's own page: it plays in
// a window of its own, on a web address of its own (a new one for every play), in a private profile that keeps nothing.
// No capability names that window, and its address is not one the program counts as its own, so nothing running in it
// may call a command. SCORM needs the course to reach the page above it (it looks for the LMS's API there): that page is
// the player's (web/player.html), which holds the stand-in LMS and the log, and can do nothing a course should not.
//
// Everything the player's page needs comes from the few addresses below, and only this window may ask:
//   GET  /player.html, /player.js, /player-sw.js, /style.css, /logo.svg   the player's own files
//   GET  /package    the package to play, as the main window gave it; once
//   POST /check      the accessibility check of the page now showing (a11y.rs); one at a time
//   POST /close      closes this window
// The course's own files are answered inside the window by its service worker (player-sw.ts), never here.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::http::{header, Method, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, WebviewUrl, WebviewWindowBuilder, Wry};

use crate::a11y;

pub const SCHEME: &str = "pdplayer";
const LABEL: &str = "player-";
/// The most a page may send for a check, so a course cannot ask for unbounded memory.
const MAX_CHECK: usize = 64 * 1024 * 1024;
/// What Play says on a Mac (open_player).
const NOT_ON_A_MAC: &str = "it does not run on a Mac yet. Checking, the report, Make it smaller, the accessibility check and translation all work as usual.";

/// A package waiting for its window to ask for it.
struct Waiting {
    token: String,
    message: Vec<u8>,
}

#[derive(Default)]
pub struct PlayerState {
    waiting: Mutex<Option<Waiting>>,
    checking: AtomicBool,
}

#[derive(serde::Deserialize)]
struct Head {
    token: String,
    name: String,
}

/// A token is 32 lower-case hex digits: it becomes part of a web address and of the window's label.
fn good_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn head_of(message: &[u8]) -> Result<Head, String> {
    let n = message.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("The message is empty.")?;
    let end = n.checked_add(4).ok_or("The message is cut short.")?;
    let head: Head = serde_json::from_slice(message.get(4..end).ok_or("The message is cut short.")?).map_err(|e| e.to_string())?;
    if !good_token(&head.token) {
        return Err("The message is not one this program sends.".into());
    }
    Ok(head)
}

/// Opens the test player on a package. The message is a 4-byte length, a JSON head (the token, the package's name and
/// the part to start at), then the package's bytes; the player's page reads the same form. Only the main window may
/// call this (capabilities/default.json). A player already open is closed: one course at a time, and never two in reach
/// of each other.
#[tauri::command]
pub async fn open_player(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    // The player hands the course its files through a service worker, and the Mac's web view runs none at an address
    // of the program's own. Until the player serves those files another way, a Mac says so instead of opening a window
    // that cannot play.
    if cfg!(target_os = "macos") {
        return Err(NOT_ON_A_MAC.into());
    }
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("The test player expects the package as bytes.".into());
    };
    let head = head_of(body)?;
    close_players(&app);
    *app.state::<PlayerState>().waiting.lock().unwrap() = Some(Waiting { token: head.token.clone(), message: body.clone() });

    let url = format!("{SCHEME}://{}.localhost/player.html", head.token).parse().map_err(|_| "The test player's address could not be made.")?;
    let host = web_host(&head.token);
    WebviewWindowBuilder::new(&app, format!("{LABEL}{}", head.token), WebviewUrl::CustomProtocol(url))
        .title(format!("Test player - {} - OpenStage Package Doctor", head.name))
        .inner_size(1200.0, 860.0)
        .min_inner_size(640.0, 480.0)
        .incognito(true)
        // https, as an LMS is: a course may trust an LRS only at an https address, and http content is blocked as it would be.
        .use_https_scheme(true)
        .disable_drag_drop_handler()
        // The window stays on the player's page: a course may not send the whole window somewhere else. (A course
        // moving about inside its own frame is not a navigation of the window.)
        .on_navigation(move |to| to.host_str() == Some(host.as_str()) && to.path() == "/player.html")
        .build()
        .map_err(|e| format!("The test player's window could not be opened: {e}"))?;
    Ok(())
}

/// Closes every test player window, and forgets a package that was waiting for one.
pub fn close_players(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(LABEL) {
            let _ = window.destroy();
        }
    }
    *app.state::<PlayerState>().waiting.lock().unwrap() = None;
}

/// The player's host as the web view sees it: WebView2 shows `scheme://host` as `https://scheme.host` (open_player asks for https).
fn web_host(token: &str) -> String {
    format!("{SCHEME}.{token}.localhost")
}

/// What a request is for. Deciding it is kept apart from answering it, so it can be tested.
#[derive(Debug, PartialEq)]
enum Route {
    File(&'static str),
    Package,
    Check,
    Close,
    Refused,
}

/// `label` is the window that asked, `host` the address it asked at (`<token>.localhost`). The player's own files are
/// public; everything else is only for the window whose token the address carries.
fn route(label: &str, host: &str, method: &Method, path: &str) -> Route {
    let Some(token) = host.strip_suffix(".localhost").filter(|t| good_token(t)) else { return Route::Refused };
    if method == Method::GET {
        match path {
            "/player.html" => return Route::File("player.html"),
            "/player.js" => return Route::File("player.js"),
            "/player-sw.js" => return Route::File("player-sw.js"),
            "/style.css" => return Route::File("style.css"),
            "/logo.svg" => return Route::File("logo.svg"),
            _ => {}
        }
    }
    if label != format!("{LABEL}{token}") {
        return Route::Refused;
    }
    match (method.as_str(), path) {
        ("GET", "/package") => Route::Package,
        ("POST", "/check") => Route::Check,
        ("POST", "/close") => Route::Close,
        _ => Route::Refused,
    }
}

/// The player page's own policy: its own files by name, the frame for the course, and nothing else.
fn policy(token: &str) -> String {
    let o = format!("https://{}", web_host(token));
    format!(
        "default-src 'none'; script-src {o}/player.js; worker-src {o}/player-sw.js; style-src {o}/style.css; img-src {o}/logo.svg data:; \
         connect-src {o}/package {o}/check {o}/close; frame-src {o}/play/; base-uri 'none'; form-action 'none'; object-src 'none'"
    )
}

fn answer(status: StatusCode, kind: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(body)
        .expect("a response with these headers is always well formed")
}

fn words(status: StatusCode, text: &str) -> Response<Vec<u8>> {
    answer(status, "text/plain; charset=utf-8", text.as_bytes().to_vec())
}

pub fn serve(ctx: UriSchemeContext<'_, Wry>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let label = ctx.webview_label().to_string();
    let host = request.uri().host().unwrap_or_default().to_string();
    let token = host.strip_suffix(".localhost").unwrap_or_default().to_string();
    match route(&label, &host, request.method(), request.uri().path()) {
        Route::File(name) => match app.asset_resolver().get(name.to_string()) {
            Some(asset) => {
                let mut out = answer(StatusCode::OK, &asset.mime_type, asset.bytes);
                if name == "player.html" {
                    if let Ok(v) = policy(&token).parse() {
                        out.headers_mut().insert(header::CONTENT_SECURITY_POLICY, v);
                    }
                }
                responder.respond(out);
            }
            None => responder.respond(words(StatusCode::NOT_FOUND, "Not found.")),
        },
        Route::Package => {
            let mut waiting = app.state::<PlayerState>().waiting.lock().unwrap().take_if(|w| w.token == token);
            responder.respond(match waiting.take() {
                Some(w) => answer(StatusCode::OK, "application/octet-stream", w.message),
                None => words(StatusCode::GONE, "The package was already given to this window."),
            });
        }
        Route::Check => {
            let body = request.into_body();
            if body.len() > MAX_CHECK {
                return responder.respond(words(StatusCode::PAYLOAD_TOO_LARGE, "The page is too large to check at once."));
            }
            if app.state::<PlayerState>().checking.swap(true, Ordering::SeqCst) {
                return responder.respond(words(StatusCode::TOO_MANY_REQUESTS, "A check is already running."));
            }
            // On a thread of its own, so a slow page does not hold up the windows; a check that fails answers in words.
            std::thread::spawn(move || {
                let done = std::panic::catch_unwind(|| {
                    let (name, root, files) = a11y::unpack_message(&body)?;
                    serde_json::to_vec(&a11y::check_package(&name, &root, &files)).map_err(|e| e.to_string())
                });
                app.state::<PlayerState>().checking.store(false, Ordering::SeqCst);
                responder.respond(match done {
                    Ok(Ok(json)) => answer(StatusCode::OK, "application/json", json),
                    Ok(Err(e)) => words(StatusCode::BAD_REQUEST, &e),
                    Err(_) => words(StatusCode::INTERNAL_SERVER_ERROR, "The accessibility check failed on this page."),
                });
            });
        }
        Route::Close => {
            responder.respond(words(StatusCode::OK, ""));
            if let Some(window) = app.get_webview_window(&label) {
                let _ = window.destroy();
            }
        }
        Route::Refused => responder.respond(words(StatusCode::FORBIDDEN, "Not for this window.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "ffffffffffffffffffffffffffffffff";

    fn at(label: &str, token: &str, method: Method, path: &str) -> Route {
        route(label, &format!("{token}.localhost"), &method, path)
    }

    #[test]
    fn the_players_own_files_are_served_and_nothing_else_by_name() {
        assert_eq!(at("main", A, Method::GET, "/player.html"), Route::File("player.html"));
        assert_eq!(at(&format!("player-{A}"), A, Method::GET, "/player-sw.js"), Route::File("player-sw.js"));
        for path in ["/", "/index.html", "/main.js", "/../index.html", "/player.html/", "/play/x/pkg/index.html"] {
            assert_eq!(at(&format!("player-{A}"), A, Method::GET, path), Route::Refused, "{path}");
        }
        assert_eq!(at("main", A, Method::POST, "/player.html"), Route::Refused);
    }

    #[test]
    fn a_package_a_check_and_closing_are_only_for_the_window_whose_address_it_is() {
        let mine = format!("player-{A}");
        assert_eq!(at(&mine, A, Method::GET, "/package"), Route::Package);
        assert_eq!(at(&mine, A, Method::POST, "/check"), Route::Check);
        assert_eq!(at(&mine, A, Method::POST, "/close"), Route::Close);
        for (method, path) in [(Method::GET, "/package"), (Method::POST, "/check"), (Method::POST, "/close")] {
            assert_eq!(at("main", A, method.clone(), path), Route::Refused);
            assert_eq!(at(&format!("player-{B}"), A, method, path), Route::Refused, "another player window");
        }
        assert_eq!(at(&mine, A, Method::POST, "/package"), Route::Refused);
        assert_eq!(at(&mine, A, Method::GET, "/check"), Route::Refused);
    }

    #[test]
    fn only_a_token_this_program_makes_is_an_address() {
        for bad in ["", "localhost", "ABCDEF6789abcdef0123456789abcdef", "0123456789abcdef", "0123456789abcdef0123456789abcde.", "x.0123456789abcdef0123456789abcdef"] {
            assert!(!good_token(bad), "{bad}");
            assert_eq!(route("main", &format!("{bad}.localhost"), &Method::GET, "/player.html"), Route::Refused, "{bad}");
        }
        assert_eq!(route("main", "localhost", &Method::GET, "/player.html"), Route::Refused);
        assert_eq!(route("main", &format!("{A}.example.com"), &Method::GET, "/player.html"), Route::Refused);
    }

    #[test]
    fn a_message_without_a_good_head_is_refused() {
        let message = |head: &str| {
            let mut m = (head.len() as u32).to_le_bytes().to_vec();
            m.extend(head.as_bytes());
            m
        };
        assert_eq!(head_of(&message(&format!(r#"{{"token":"{A}","name":"a.zip","part":0}}"#))).unwrap().name, "a.zip");
        assert!(head_of(&message(r#"{"token":"../evil","name":"a.zip"}"#)).is_err());
        assert!(head_of(&[]).is_err());
        assert!(head_of(&[255, 255, 255, 255, 1]).is_err());
    }

    #[test]
    fn the_page_policy_names_its_own_files_only() {
        let p = policy(A);
        assert!(p.starts_with("default-src 'none'"));
        assert!(p.contains(&format!("script-src https://pdplayer.{A}.localhost/player.js;")));
        assert!(!p.contains("'self'") && !p.contains("unsafe"));
    }
}
