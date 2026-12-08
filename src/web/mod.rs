pub mod app_web;
pub mod assets;
pub mod assist;
pub mod auth;
pub mod authapi;
pub mod clientlog;
pub mod http;
pub mod login;
pub mod pack;
pub mod push;
pub mod remote;
pub mod tailnet;
pub mod tap;
pub mod voice;
pub mod webauthn;
pub mod ws;

#[cfg(test)]
mod login_tests;
#[cfg(test)]
mod tests;

use crate::app::AppEvent;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub const PROTO: u32 = 1;

pub const KEEP_IDLE: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug)]
pub enum ToApp {
    Hello(u64),

    Say {
        client: u64,
        text: String,
        images: Vec<Vec<u8>>,
        raw: bool,
    },

    Answer {
        client: u64,
        id: String,
        choice: String,
    },

    Typed(u64),

    Viewing {
        client: u64,
        uid: u64,
    },

    Resize {
        client: u64,
        uid: u64,
        size: Option<(u16, u16)>,

        by: Option<String>,
    },

    Gone(u64),

    Voice {
        client: u64,
        on: Option<bool>,
        mode: String,
        talk: Option<bool>,
    },

    VoiceCtl {
        client: u64,
        v: serde_json::Value,
    },

    Git {
        client: u64,
        v: serde_json::Value,
    },

    BrowserView {
        client: u64,
        v: serde_json::Value,
    },

    Embedded {
        client: u64,
        v: serde_json::Value,
    },

    Shell {
        client: u64,
        v: serde_json::Value,
    },

    OpenExt {
        client: u64,
        v: serde_json::Value,
    },

    Apps {
        client: u64,
        v: serde_json::Value,
    },

    Accounts {
        client: u64,
        v: serde_json::Value,
    },
}

pub struct Client {
    pub id: u64,
    pub out: Arc<tap::Outbox>,

    pub ready: AtomicBool,

    pub gz: AtomicBool,

    pub mic: Mutex<Option<Arc<crate::voice::audio::WebMic>>>,

    pub view: Mutex<serde_json::Value>,

    pub tts: Mutex<Option<crate::voice::web_tts::WebTts>>,

    pub sid: Mutex<Option<String>>,

    pub remote: AtomicBool,
}

pub type TsRun = Arc<dyn Fn(&[String]) -> Option<(bool, String)> + Send + Sync>;

#[derive(Default)]
pub struct Conn {
    tailscale: Option<bool>,
}

pub struct Hub {
    pub port: u16,
    pub(crate) token: String,
    hosts: Vec<String>,
    tx: Sender<AppEvent>,
    next: AtomicU64,
    clients: Mutex<Vec<Arc<Client>>>,
    limiter: Mutex<auth::Limiter>,

    stopped: AtomicBool,

    tailnet: Option<Arc<tailnet::Tailnet>>,

    pub assets: Arc<assets::Assets>,

    pub login: login::Login,

    pub ts_run: Mutex<TsRun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Loopback,

    Tailnet,
}

#[derive(Default)]
pub struct Opts {
    pub hosts: Vec<String>,
    pub tailnet: Option<Arc<tailnet::Tailnet>>,

    pub ip_port: Option<u16>,

    pub assets_dir: Option<std::path::PathBuf>,
}

impl Opts {
    pub fn from_config(cfg: &crate::config::WebCfg) -> Opts {
        let tailnet = cfg
            .tailnet_sign_in
            .then(|| Arc::new(tailnet::Tailnet::system(&cfg.tailnet_users)));

        let ip = cfg.tailnet_ip && tailnet.is_some() && !crate::demo::active();
        Opts {
            hosts: cfg.hosts.clone(),
            ip_port: ip.then_some(cfg.ip_port),
            assets_dir: assets::dir_for(cfg),
            tailnet,
        }
    }
}

impl Hub {
    pub fn new(
        port: u16,
        token: String,
        hosts: Vec<String>,
        tailnet: Option<Arc<tailnet::Tailnet>>,
        tx: Sender<AppEvent>,
    ) -> Arc<Hub> {
        clientlog::set_secret(&token);
        Arc::new(Hub {
            port,
            token,
            hosts,
            tx,
            next: AtomicU64::new(1),
            clients: Mutex::new(vec![]),
            limiter: Mutex::new(auth::Limiter::default()),
            stopped: AtomicBool::new(false),
            tailnet,
            assets: assets::Assets::embedded(),
            login: login::Login::open(crate::config::app_home()),
            ts_run: Mutex::new(Arc::new(remote::system_run)),
        })
    }

    pub fn tailnet(&self) -> Option<&Arc<tailnet::Tailnet>> {
        self.tailnet.as_ref()
    }

    fn host_ok(&self, host: &str) -> bool {
        auth::host_ok(host, &self.hosts)
            || self.tailnet.as_ref().is_some_and(|t| {
                let ips: Vec<String> = t.own_ips().iter().map(|i| i.to_string()).collect();
                auth::host_ok(host, &ips)
            })
    }

    fn identity(&self, req: &http::Request, peer: SocketAddr, via: Via) -> tailnet::Who {
        use tailnet::Who;
        let Some(t) = &self.tailnet else {
            return Who::Unknown;
        };
        match via {
            Via::Tailnet => t.by_ip(peer.ip()),
            Via::Loopback => {
                let logins: Vec<&str> = req
                    .headers
                    .iter()
                    .filter(|(k, _)| k.eq_ignore_ascii_case("tailscale-user-login"))
                    .map(|(_, v)| v.as_str())
                    .collect();
                let [login] = logins[..] else {
                    return Who::Unknown;
                };

                if !peer.ip().is_loopback() || !auth::ts_net_host(req.header("host").unwrap_or(""))
                {
                    crate::log::info(
                        "web: tailnet identity headers ignored (not via tailscale serve)",
                    );
                    return Who::Unknown;
                }
                if !auth::via_tailscale(peer) {
                    crate::log::info(
                        "web: tailnet identity headers from a local process were refused",
                    );
                    return Who::Unknown;
                }

                let from = req
                    .header("x-forwarded-for")
                    .and_then(|v| v.split(',').next())
                    .and_then(|v| v.trim().parse::<std::net::IpAddr>().ok());
                match from {
                    Some(ip) if !t.own_ips().contains(&ip) => t.judge(login),
                    _ => {
                        crate::log::info(
                            "web: tailnet sign in from this Mac itself needs the token",
                        );
                        Who::Unknown
                    }
                }
            }
        }
    }

    pub fn stop(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        for c in self.clients() {
            c.out.close();
        }
        let _ = TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], self.port)),
            std::time::Duration::from_millis(300),
        );
        crate::log::info(&format!("web: stopped serving port {}", self.port));
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub fn clients(&self) -> Vec<Arc<Client>> {
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn client(&self, id: u64) -> Option<Arc<Client>> {
        self.clients().into_iter().find(|c| c.id == id)
    }

    pub fn any_ready(&self) -> bool {
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|c| c.ready.load(Ordering::Relaxed))
    }

    pub fn broadcast(&self, frame: &str) {
        for c in self.clients() {
            if c.ready.load(Ordering::Relaxed) {
                c.out.text(frame.to_string());
            }
        }
    }

    pub(crate) fn add(&self) -> Arc<Client> {
        let c = Arc::new(Client {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            out: tap::Outbox::new(),
            ready: AtomicBool::new(false),
            gz: AtomicBool::new(false),
            mic: Mutex::new(None),
            view: Mutex::new(serde_json::Value::Null),
            tts: Mutex::new(None),
            sid: Mutex::new(None),
            remote: AtomicBool::new(false),
        });
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Arc::clone(&c));
        c
    }

    fn remove(&self, id: u64) {
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|c| c.id != id);
        let _ = self.tx.send(AppEvent::Web(ToApp::Gone(id)));
    }

    pub fn send(&self, ev: ToApp) -> bool {
        self.tx.send(AppEvent::Web(ev)).is_ok()
    }

    pub fn events(&self) -> &Sender<AppEvent> {
        &self.tx
    }

    pub fn authed(&self, req: &http::Request) -> bool {
        let want = auth::cookie_value(&self.token);
        req.header("cookie")
            .and_then(|c| auth::cookie_in(c, auth::COOKIE))
            .is_some_and(|v| auth::same(v.as_bytes(), want.as_bytes()))
    }

    fn is_remote(
        &self,
        req: &http::Request,
        peer: SocketAddr,
        via: Via,
        conn: &mut Conn,
        deep: bool,
    ) -> bool {
        if via != Via::Loopback || !peer.ip().is_loopback() {
            return true;
        }
        if crate::config::env_var("WEB_ALL_REMOTE").is_some() {
            return true;
        }
        if !auth::loopback_host(req.header("host").unwrap_or("")) {
            return true;
        }
        if req.headers.iter().any(|(k, _)| {
            let k = k.to_ascii_lowercase();
            k.starts_with("x-forwarded-")
                || k.starts_with("tailscale-")
                || matches!(
                    k.as_str(),
                    "forwarded" | "x-real-ip" | "via" | "cf-connecting-ip" | "true-client-ip"
                )
        }) {
            return true;
        }
        deep && *conn
            .tailscale
            .get_or_insert_with(|| auth::proxied_by_tailscale(peer))
    }

    pub fn kick_stale(&self) {
        let login_on = self.login.enabled();
        let now = login::now();
        for c in self.clients() {
            let sid = c.sid.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let stale = match sid {
                Some(s) => !self.login.session_live(&s, now),
                None => login_on && c.remote.load(Ordering::Relaxed),
            };
            if stale {
                crate::log::info(&format!("web: client {} was signed out", c.id));
                c.out.close();
            }
        }
    }

    pub fn handle(self: &Arc<Self>, s: TcpStream, via: Via) {
        let Ok(peer) = s.peer_addr() else {
            return;
        };
        self.handle_from(s, peer, via);
    }

    pub fn handle_from(self: &Arc<Self>, mut s: TcpStream, peer: SocketAddr, via: Via) {
        let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(15)));
        let _ = s.set_nodelay(true);

        if via == Via::Tailnet && !tailnet::in_tailnet(peer.ip()) {
            crate::log::info("web: refused a non-tailnet peer on the tailnet address");
            return;
        }

        let mut first = true;
        let mut conn = Conn::default();
        loop {
            let Some(req) = http::read_head(&mut s) else {
                if first {
                    let _ = http::text(&mut s, "400 Bad Request", "bad request");
                }
                return;
            };
            first = false;
            let ws = req.path == "/ws";
            let keep = req.keep_alive && !ws;
            http::set_keep(keep);
            if self.route(&mut s, req, peer, via, &mut conn).is_err() || !keep {
                return;
            }
            let _ = s.set_read_timeout(Some(KEEP_IDLE));
        }
    }

    fn local_peer(&self, ip: IpAddr) -> bool {
        ip.is_loopback()
            || self
                .tailnet
                .as_ref()
                .is_some_and(|t| t.own_ips().contains(&ip))
    }

    fn route(
        self: &Arc<Self>,
        s: &mut TcpStream,
        req: http::Request,
        peer: SocketAddr,
        via: Via,
        conn: &mut Conn,
    ) -> std::io::Result<()> {
        let host = req.header("host").unwrap_or("").to_string();
        if !self.host_ok(&host) {
            return http::text(s, "421 Misdirected Request", "unknown host");
        }

        let login_on = self.login.enabled();
        let remote = self.is_remote(&req, peer, via, conn, login_on);
        let gate = remote && login_on;
        let sid = req
            .header("cookie")
            .and_then(login::session_from_cookie)
            .and_then(|v| self.login.check_session(v, login::now()));
        let authed = sid.is_some() || (!gate && self.authed(&req));

        if req.path.starts_with("/auth/") {
            let cx = authapi::Ctx {
                peer,
                remote,
                gate,
                sid: sid.clone(),
                authed,
            };
            return self.auth_api(s, &req, &cx);
        }
        if req.path == "/login" {
            if req.method != "GET" && req.method != "HEAD" {
                return http::text(s, "405 Method Not Allowed", "GET only");
            }
            if http::serve_page(s, &req, &self.assets.current(), "login.html", "200 OK")? {
                return Ok(());
            }
            return http::text(s, "404 Not Found", "not found");
        }

        if req.method == "POST" && req.path == "/api/glowline/act" {
            if via != Via::Loopback || !peer.ip().is_loopback() {
                return http::text(s, "403 Forbidden", "loopback only");
            }
            if auth::from_inside(peer, self.local_peer(peer.ip())) {
                return http::text(s, "403 Forbidden", "not from inside GodTerm");
            }
            let Some(tok) = req.param("t") else {
                return http::text(s, "403 Forbidden", "missing token");
            };
            if !auth::same(tok.as_bytes(), self.token.as_bytes()) {
                return http::text(s, "403 Forbidden", "wrong token");
            }
            let Some(op) = req.param("op") else {
                return http::text(s, "400 Bad Request", "missing op");
            };
            let Some(tab) = req.param("tab") else {
                return http::text(s, "400 Bad Request", "missing tab");
            };
            let uid = tab.strip_prefix('t').unwrap_or(&tab).parse::<u64>().ok();
            match op {
                "approve" | "always" | "deny" => {
                    let Some(uid) = uid else {
                        return http::text(s, "400 Bad Request", "bad tab id");
                    };
                    let choice = match op {
                        "always" => "always",
                        "deny" => "no",
                        _ => "yes",
                    };
                    self.send(ToApp::Answer {
                        client: 0,
                        id: format!("tab:{uid}"),
                        choice: choice.into(),
                    });
                }
                "interrupt" => {
                    let (rtx, _) = std::sync::mpsc::channel();
                    let _ = self.tx.send(AppEvent::Control(
                        "press_key".into(),
                        serde_json::json!({"tab": tab, "key": "escape"}),
                        rtx,
                    ));
                }
                "open" => {
                    let (rtx, _) = std::sync::mpsc::channel();
                    let _ = self.tx.send(AppEvent::Control(
                        "web_show".into(),
                        serde_json::json!({"tab": tab}),
                        rtx,
                    ));
                    if cfg!(target_os = "macos") {
                        let target_url = format!("godterm://tab/{tab}");
                        let _ = std::process::Command::new("/usr/bin/open")
                            .arg(&target_url)
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn();
                    }
                }
                _ => return http::text(s, "400 Bad Request", "unknown op"),
            }
            return http::respond(
                s,
                "200 OK",
                &[
                    ("Content-Type", "application/json".into()),
                    ("Cache-Control", "no-store".into()),
                ],
                br#"{"ok":true}"#,
                false,
            );
        }

        if req.method == "POST" && req.path == "/share" {
            return http::respond(s, "303 See Other", &[("Location", "/".into())], &[], false);
        }
        if req.method != "GET" && req.method != "HEAD" {
            return http::text(s, "405 Method Not Allowed", "GET only");
        }

        let inside = || {
            let i = auth::from_inside(peer, self.local_peer(peer.ip()));
            if i {
                crate::log::info("web: refused a connection from a process GodTerm started");
            }
            i
        };
        if (req.param("t").is_some() || req.path == "/ws") && inside() {
            return http::text(
                s,
                "403 Forbidden",
                "not from inside GodTerm: its tabs get the read-only control socket",
            );
        }
        if gate && req.param("t").is_some() {
            crate::log::info("web: a token link was refused: login is on for remote requests");
            return http::text(
                s,
                "403 Forbidden",
                "Login is on for remote access: sign in with a passkey at /login. The token link works on this Mac only.",
            );
        }
        if let Some(t) = req.param("t") {
            let now = std::time::Instant::now();
            let mut lim = self.limiter.lock().unwrap_or_else(|e| e.into_inner());
            if lim.blocked(now) {
                crate::log::info("web: login refused: too many wrong tokens, waiting");
                return http::text(
                    s,
                    "429 Too Many Requests",
                    "too many wrong tokens; wait a minute",
                );
            }
            if !auth::same(t.as_bytes(), self.token.as_bytes()) {
                lim.fail(now);
                drop(lim);
                crate::log::info("web: a login with a wrong token");
                return http::text(s, "403 Forbidden", "wrong token");
            }
            drop(lim);
            let q = req.query_without("t");
            let to = if q.is_empty() {
                req.path.clone()
            } else {
                format!("{}?{q}", req.path)
            };
            crate::log::info("web: a browser logged in");
            return http::respond(
                s,
                "303 See Other",
                &[
                    ("Location", to),
                    (
                        "Set-Cookie",
                        auth::set_cookie(&self.token, https(&req, via)),
                    ),
                    ("Cache-Control", "no-store".into()),
                ],
                &[],
                false,
            );
        }

        if http::public(&req.path) && !authed {
            if http::serve_static(s, &req, &self.assets.current(), &[])? {
                return Ok(());
            }
            return http::text(s, "404 Not Found", "not found");
        }

        let mut signed_in = None;
        if !authed && gate {
            let page = req.path == "/" || req.path == "/index.html";
            if page
                && req
                    .header("accept")
                    .is_some_and(|a| a.contains("text/html"))
            {
                return http::respond(
                    s,
                    "303 See Other",
                    &[
                        ("Location", "/login".into()),
                        ("Cache-Control", "no-store".into()),
                    ],
                    &[],
                    false,
                );
            }
            return http::text(s, "401 Unauthorized", "Sign in with a passkey at /login.");
        }
        if !authed {
            match self.identity(&req, peer, via) {
                tailnet::Who::Allowed(login) => {
                    crate::log::info(&format!("web: {login} signed in by tailnet identity"));
                    signed_in = Some(login);
                }
                tailnet::Who::Refused(login) => {
                    crate::log::info(&format!("web: refused tailnet user {login}"));
                    return http::text(s, "403 Forbidden", &tailnet::refused_text(&login));
                }
                tailnet::Who::Unknown => {
                    let page = req.path == "/" || req.path == "/index.html";
                    if page
                        && req
                            .header("accept")
                            .is_some_and(|a| a.contains("text/html"))
                        && http::serve_page(
                            s,
                            &req,
                            &self.assets.current(),
                            "signin.html",
                            "401 Unauthorized",
                        )?
                    {
                        return Ok(());
                    }
                    return http::text(
                        s,
                        "401 Unauthorized",
                        "Open the link `godterm web-url` prints to sign in.",
                    );
                }
            }
        }
        if req.path == "/ws" {
            if !req.wants_upgrade() {
                return http::text(s, "426 Upgrade Required", "websocket only");
            }

            if !auth::origin_ok(req.header("origin"), &host, req.header("x-forwarded-host")) {
                crate::log::info("web: a WebSocket from another origin was refused");
                return http::text(s, "403 Forbidden", "bad origin");
            }

            return ws::accept(self, s.try_clone()?, &req, sid, remote);
        }
        let cookie: Vec<(&str, String)> = if signed_in.is_some() {
            vec![(
                "Set-Cookie",
                auth::set_cookie(&self.token, https(&req, via)),
            )]
        } else {
            vec![]
        };
        if req.path == "/api/chat-image" {
            let Some(raw) = req.param("path") else {
                return http::text(s, "400 Bad Request", "missing path");
            };
            let preview =
                crate::chat_images::PreviewSpec::from_query(req.param("w"), req.param("q"));
            return match crate::chat_images::read_for_web_preview(raw, preview) {
                Ok((mime, body)) => http::respond(
                    s,
                    "200 OK",
                    &[
                        ("Content-Type", mime.to_string()),
                        ("Cache-Control", "private, max-age=3600".into()),
                        ("X-Content-Type-Options", "nosniff".into()),
                    ],
                    &body,
                    req.method == "HEAD",
                ),
                Err(crate::chat_images::ServeError::NotFound) => {
                    http::text(s, "404 Not Found", "not found")
                }
                Err(crate::chat_images::ServeError::Forbidden(msg)) => {
                    http::text(s, "403 Forbidden", &msg)
                }
            };
        }
        if let Some(name) = req.path.strip_prefix("/avatar/") {
            return match crate::tab_avatar::read_stored(name) {
                Some(body) => http::respond(
                    s,
                    "200 OK",
                    &[
                        ("Content-Type", crate::tab_avatar::mime(name).to_string()),
                        (
                            "Cache-Control",
                            "private, max-age=31536000, immutable".into(),
                        ),
                        (
                            "Content-Security-Policy",
                            "default-src 'none'; style-src 'unsafe-inline'; sandbox".into(),
                        ),
                        ("X-Content-Type-Options", "nosniff".into()),
                    ],
                    &body,
                    req.method == "HEAD",
                ),
                None => http::text(s, "404 Not Found", "not found"),
            };
        }
        if http::serve_static(s, &req, &self.assets.current(), &cookie)? {
            return Ok(());
        }
        http::text(s, "404 Not Found", "not found")
    }
}

fn https(req: &http::Request, via: Via) -> bool {
    via == Via::Loopback && req.https()
}

#[cfg(test)]
pub fn start(port: u16, hosts: Vec<String>, tx: Sender<AppEvent>) -> anyhow::Result<Arc<Hub>> {
    start_with(
        port,
        || Opts {
            hosts,
            ..Opts::default()
        },
        tx,
    )
}

pub fn start_with(
    port: u16,
    opts: impl FnOnce() -> Opts,
    tx: Sender<AppEvent>,
) -> anyhow::Result<Arc<Hub>> {
    let token = auth::load_or_create()?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| anyhow::anyhow!("binding 127.0.0.1:{port}: {e}"))?;
    let port = listener.local_addr()?.port();
    let opts = opts();
    let mut hosts = opts.hosts;
    if opts.tailnet.is_none() {
        hosts.extend(tailscale_ips());
    }
    let mut hub = Hub::new(port, token, hosts, opts.tailnet, tx);
    if let Some(dir) = opts.assets_dir {
        if let Some(h) = Arc::get_mut(&mut hub) {
            h.assets = assets::Assets::from_dir(dir);
        }
        let w = Arc::downgrade(&hub);
        std::thread::Builder::new()
            .name("web-assets".into())
            .spawn(move || watch_assets(w, assets::WATCH_EVERY))?;
    }
    let h = Arc::clone(&hub);
    std::thread::Builder::new()
        .name("web".into())
        .spawn(move || accept_loop(h, listener, Via::Loopback, None))?;
    let w = Arc::downgrade(&hub);
    std::thread::Builder::new()
        .name("web-login".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let Some(h) = w.upgrade() else {
                return;
            };
            if h.is_stopped() {
                return;
            }
            h.kick_stale();
        })?;
    crate::log::info(&format!("web: serving http://127.0.0.1:{port}"));
    if let Some(ip_port) = opts.ip_port {
        let h = Arc::clone(&hub);
        std::thread::Builder::new()
            .name("web-ip".into())
            .spawn(move || keep_ip_listener(h, ip_port, IP_RETRY, IP_RECHECK))?;
    }
    Ok(hub)
}

pub fn watch_assets(hub: std::sync::Weak<Hub>, every: std::time::Duration) {
    loop {
        std::thread::sleep(every);
        let Some(h) = hub.upgrade() else {
            return;
        };
        if h.is_stopped() {
            return;
        }
        if let Some(build) = h.assets.poll() {
            h.broadcast(&serde_json::json!({"t": "build", "build": build}).to_string());
        }
    }
}

fn accept_loop(h: Arc<Hub>, listener: TcpListener, via: Via, alive: Option<Arc<AtomicBool>>) {
    for conn in listener.incoming().flatten() {
        if h.is_stopped() || alive.as_ref().is_some_and(|a| !a.load(Ordering::SeqCst)) {
            break;
        }
        let h = Arc::clone(&h);
        let _ = std::thread::Builder::new()
            .name("web-conn".into())
            .spawn(move || h.handle(conn, via));
    }
}

pub const IP_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

pub const IP_RECHECK: std::time::Duration = std::time::Duration::from_secs(30);

pub fn keep_ip_listener(
    h: Arc<Hub>,
    port: u16,
    retry: std::time::Duration,
    recheck: std::time::Duration,
) {
    let Some(t) = h.tailnet().cloned() else {
        return;
    };
    let mut bound: Option<(SocketAddr, Arc<AtomicBool>)> = None;
    let mut said = false;
    let close = |b: (SocketAddr, Arc<AtomicBool>)| {
        b.1.store(false, Ordering::SeqCst);

        let _ = TcpStream::connect_timeout(&b.0, std::time::Duration::from_millis(300));
    };
    let mut first = true;
    while !h.is_stopped() {
        if !first {
            t.refresh();
        }
        first = false;
        let want = t.ipv4();
        if bound.as_ref().map(|b| b.0.ip()) != want {
            if let Some(b) = bound.take() {
                crate::log::info(&format!("web: the tailnet address left {}", b.0));
                close(b);
            }
            if let Some(ip) = want {
                match TcpListener::bind((ip, port)) {
                    Ok(l) => {
                        let addr = l.local_addr().unwrap_or(SocketAddr::new(ip, port));
                        let alive = Arc::new(AtomicBool::new(true));
                        let (h2, a2) = (Arc::clone(&h), Arc::clone(&alive));
                        if std::thread::Builder::new()
                            .name("web-ip-accept".into())
                            .spawn(move || accept_loop(h2, l, Via::Tailnet, Some(a2)))
                            .is_ok()
                        {
                            crate::log::info(&format!("web: serving http://{addr} (tailnet)"));
                            bound = Some((addr, alive));
                            said = false;
                        }
                    }
                    Err(e) => {
                        if !said {
                            crate::log::error(&format!(
                                "web: binding {ip}:{port}: {e}; trying again every {} s",
                                retry.as_secs()
                            ));
                            said = true;
                        }
                    }
                }
            }
        }
        let wait = if bound.is_some() { recheck } else { retry };
        let until = std::time::Instant::now() + wait;
        while !h.is_stopped() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    if let Some(b) = bound.take() {
        close(b);
    }
}

pub fn wanted(cfg: &crate::config::Config) -> bool {
    cfg.web.enabled
        || std::env::args()
            .any(|a| a == "--web" || a == "--headless" || a == "serve" || a == "daemon")
}

pub fn resolved_app_mode(cfg: &crate::config::Config) -> &'static str {
    match cfg.web.app_mode.trim().to_lowercase().as_str() {
        "gui" | "web" => "gui",
        "tui" | "cli" | "terminal" => "tui",
        _ => {
            if cfg.web.enabled {
                "gui"
            } else {
                "tui"
            }
        }
    }
}

pub fn local_url() -> anyhow::Result<String> {
    let cfg = crate::config::Config::load_or_init().unwrap_or_default();
    let p = port(&cfg);
    let token = auth::load_or_create()?;
    Ok(format!("http://127.0.0.1:{p}/?t={token}"))
}

pub fn port(cfg: &crate::config::Config) -> u16 {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--web-port")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| p.parse().ok())
        .or_else(|| crate::config::env_var("WEB_PORT").and_then(|p| p.parse().ok()))
        .unwrap_or(cfg.web.port)
}

pub fn url_command() -> anyhow::Result<()> {
    let cfg = crate::config::Config::load_or_init().unwrap_or_default();
    let port = port(&cfg);
    let token = auth::load_or_create()?;
    let name = tailscale_name();
    if cfg.web.tailnet_sign_in && name.is_some() {
        let name = name.clone().unwrap_or_default();
        let t = tailnet::Tailnet::system(&cfg.web.tailnet_users);
        let who = t.allowed();
        println!("tailscale: https://{name}:{port}/");
        if cfg.web.tailnet_ip && !crate::demo::active() {
            if let Some(ip) = t.ipv4() {
                println!("tailnet IP: http://{ip}:{}/", cfg.web.ip_port);
            }
        }
        println!(
            "  (no token: signs in {})",
            if who.is_empty() {
                "nobody yet (tailscale gave no owner; set [web] tailnet_users)".to_string()
            } else {
                who.join(", ")
            }
        );
        println!("local:     http://127.0.0.1:{port}/?t={token}");
        println!();
        println!(
            "(the https link needs: tailscale serve --bg --https={port} http://127.0.0.1:{port})"
        );
    } else {
        println!("local:     http://127.0.0.1:{port}/?t={token}");
        match name {
            Some(name) => {
                println!("tailscale: https://{name}:{port}/?t={token}");
                println!();
                println!("(the tailnet link needs: tailscale serve --bg --https={port} http://127.0.0.1:{port})");
            }
            None => println!("tailscale: not running (or not installed)"),
        }
    }
    if !cfg.web.enabled {
        println!();
        println!(
            "The web app is off: set [web] enabled = true in config.toml, or start godterm --web."
        );
    }
    Ok(())
}

fn tailscale_name() -> Option<String> {
    let v = tailscale_self()?;
    let name = v["DNSName"].as_str()?.trim_end_matches('.');
    (!name.is_empty()).then(|| name.to_string())
}

fn tailscale_ips() -> Vec<String> {
    tailscale_self()
        .and_then(|v| v["TailscaleIPs"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|ip| ip.as_str().map(str::to_string))
        .collect()
}

fn tailscale_self() -> Option<serde_json::Value> {
    let mut v = tailnet::cli(&["status", "--json"])?;
    Some(v["Self"].take())
}
