//! Datos locales de Claude Code: última sesión, tokens y límites del plan.
//! Solo lee transcripciones y el estado de las sesiones; nunca las credenciales.
use crate::config::{data_dir, home};
use crate::idiomas::t;
use chrono::{DateTime, Local, NaiveDate};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_write: u64,
    pub cache_read: u64,
}
impl Tokens {
    /// Tokens nuevos. La lectura de caché va aparte porque repite el contexto en cada turno.
    pub fn fresh(&self) -> u64 {
        self.input + self.output + self.cache_write
    }
    fn add(&mut self, o: &Tokens) {
        self.input += o.input;
        self.output += o.output;
        self.cache_write += o.cache_write;
        self.cache_read += o.cache_read;
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub modified: i64,
    pub pid: Option<u32>,
    pub busy: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Limit {
    pub percent: f64,
    pub resets_at: i64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Snapshot {
    pub sessions: Vec<Session>,
    pub today: Tokens,
    pub week: Tokens,
    pub five_hour: Option<Limit>,
    pub seven_day: Option<Limit>,
}

/// Sesiones fijadas en el dock: se listan aunque sean antiguas.
pub static PINNED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Cuántas se listan, además de las fijadas y las abiertas.
const RECENT: usize = 12;

#[derive(Default)]
struct FileState {
    offset: u64,
    /// El que se pone con /rename; manda sobre el automático, que se sigue escribiendo después.
    name: String,
    title: String,
    first_prompt: String,
    cwd: String,
    sdk: bool,
}

/// Cada cuánto se recorren todas las carpetas; entre medias solo se leen las sesiones abiertas.
const WALK: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Reader {
    /// Transcripciones del último recorrido, la más reciente primero.
    found: Vec<(PathBuf, SystemTime, u32)>,
    walked: Option<Instant>,
    live: Vec<String>,
    files: HashMap<PathBuf, FileState>,
    /// Un mensaje ocupa varias líneas con el mismo consumo: se cuenta una vez por id.
    messages: HashMap<String, (NaiveDate, Tokens)>,
}

fn claude_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".claude"))
}

fn collect(dir: &PathBuf, depth: u32, out: &mut Vec<(PathBuf, SystemTime, u32)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let p = e.path();
        if m.is_dir() {
            if depth < 5 {
                collect(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|x| x == "jsonl") {
            out.push((p, m.modified().unwrap_or(SystemTime::UNIX_EPOCH), depth));
        }
    }
}

impl Reader {
    pub fn poll(&mut self) -> Snapshot {
        let recent = SystemTime::now() - Duration::from_secs(8 * 86400);
        let live = live_sessions();
        let mut open: Vec<String> = live.keys().cloned().collect();
        open.sort();
        let all = open != self.live || self.walked.is_none_or(|t| t.elapsed() >= WALK) || {
            // Una sesión recién abierta no tiene archivo hasta el primer mensaje.
            open.iter().any(|id| !self.found.iter().any(|f| f.0.file_stem().is_some_and(|s| s == id.as_str())))
        };
        let mut files = std::mem::take(&mut self.found);
        if all {
            files.clear();
            collect(&claude_dir().join("projects"), 0, &mut files);
            (self.walked, self.live) = (Some(Instant::now()), open);
        } else {
            for f in files.iter_mut().filter(|f| f.0.file_stem().and_then(|s| s.to_str()).is_some_and(|s| live.contains_key(s))) {
                f.1 = std::fs::metadata(&f.0).and_then(|m| m.modified()).unwrap_or(f.1);
            }
        }
        files.sort_by(|a, b| b.1.cmp(&a.1));
        let pinned = PINNED.lock().map(|p| p.clone()).unwrap_or_default();
        let id_of = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let kept = |id: &String| live.contains_key(id) || pinned.contains(id);
        let mut mains = 0;
        for (path, modified, depth) in &files {
            if *depth == 1 {
                mains += 1;
            }
            if !all && !live.contains_key(&id_of(path)) {
                continue;
            }
            if *modified > recent || (*depth == 1 && (mains <= RECENT + 4 || kept(&id_of(path)))) {
                self.read_new(path);
            }
        }

        let today = Local::now().date_naive();
        let week_start = today - chrono::Days::new(6);
        self.messages.retain(|_, (d, _)| *d >= week_start);
        let mut s = Snapshot::default();
        for (day, t) in self.messages.values() {
            s.week.add(t);
            if *day == today {
                s.today.add(t);
            }
        }

        let mut others = 0;
        for (path, modified, _) in files.iter().filter(|f| f.2 == 1) {
            let Some(f) = self.files.get(path) else { continue };
            if f.sdk || f.cwd.is_empty() {
                continue;
            }
            let id = id_of(path);
            if !kept(&id) {
                others += 1;
                if others > RECENT {
                    continue;
                }
            }
            let l = live.get(&id);
            let title = [&f.name, &f.title, &f.first_prompt].into_iter().find(|t| !t.is_empty()).cloned();
            s.sessions.push(Session {
                title: title.unwrap_or_else(|| t!("untitled_session").into()),
                cwd: f.cwd.clone(),
                modified: DateTime::<Local>::from(*modified).timestamp(),
                pid: l.map(|l| l.0),
                busy: l.is_some_and(|l| l.1),
                id,
            });
        }
        (s.five_hour, s.seven_day) = read_limits();
        self.found = files;
        s
    }

    fn read_new(&mut self, path: &PathBuf) {
        let st = self.files.entry(path.clone()).or_default();
        let Ok(mut f) = std::fs::File::open(path) else { return };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < st.offset {
            st.offset = 0;
        }
        if len == st.offset || f.seek(SeekFrom::Start(st.offset)).is_err() {
            return;
        }
        let mut buf = vec![];
        if f.read_to_end(&mut buf).is_err() {
            return;
        }
        // Solo líneas completas: la última puede estar a medio escribir.
        let Some(end) = buf.iter().rposition(|b| *b == b'\n') else { return };
        st.offset += end as u64 + 1;
        for line in buf[..end].split(|b| *b == b'\n') {
            let Ok(v) = serde_json::from_slice::<Value>(line) else { continue };
            if st.cwd.is_empty() {
                if let Some(c) = v["cwd"].as_str() {
                    st.cwd = c.into();
                }
            }
            if v["entrypoint"].as_str().is_some_and(|e| e.starts_with("sdk")) {
                st.sdk = true;
            }
            match v["type"].as_str() {
                Some("ai-title") => st.title = v["aiTitle"].as_str().unwrap_or("").into(),
                Some("custom-title") => st.name = v["customTitle"].as_str().unwrap_or("").into(),
                Some("last-prompt") if st.first_prompt.is_empty() => {
                    st.first_prompt = v["lastPrompt"].as_str().unwrap_or("").chars().take(80).collect()
                }
                Some("assistant") => {
                    let m = &v["message"];
                    let u = &m["usage"];
                    let (Some(id), true) = (m["id"].as_str(), u.is_object()) else { continue };
                    let Some(ts) = v["timestamp"].as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok()) else {
                        continue;
                    };
                    let n = |k: &str| u[k].as_u64().unwrap_or(0);
                    let t = Tokens {
                        input: n("input_tokens"),
                        output: n("output_tokens"),
                        cache_write: n("cache_creation_input_tokens"),
                        cache_read: n("cache_read_input_tokens"),
                    };
                    let day = ts.with_timezone(&Local).date_naive();
                    let e = self.messages.entry(id.to_string()).or_insert((day, t));
                    if t.output >= e.1.output {
                        e.1 = t;
                    }
                }
                _ => {}
            }
        }
    }
}

/// id de sesión -> (pid, ocupada)
fn live_sessions() -> HashMap<String, (u32, bool)> {
    let mut out = HashMap::new();
    let Ok(rd) = std::fs::read_dir(claude_dir().join("sessions")) else { return out };
    for e in rd.flatten() {
        // Los .key contienen secretos: ni se abren.
        if e.path().extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Some(v) = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
            continue;
        };
        if let (Some(pid), Some(id)) = (v["pid"].as_u64(), v["sessionId"].as_str()) {
            if crate::windows_list::process_alive(pid as u32) {
                out.insert(id.to_string(), (pid as u32, v["status"] == "busy"));
            }
        }
    }
    out
}

fn limits_path() -> PathBuf {
    data_dir().join("limits.json")
}

fn read_limits() -> (Option<Limit>, Option<Limit>) {
    let v: Value =
        std::fs::read(limits_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let now = Local::now().timestamp();
    let get = |k: &str| {
        let l = Limit { percent: v[k]["used_percentage"].as_f64()?, resets_at: v[k]["resets_at"].as_f64()? as i64 };
        // Pasado el reinicio, el dato guardado ya no vale.
        (l.resets_at > now).then_some(l)
    };
    (get("five_hour"), get("seven_day"))
}

/// `liquid-dock --statusline`: Claude Code entrega aquí su estado en JSON por la entrada estándar.
pub fn statusline() {
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    let v: Value = serde_json::from_str(&s).unwrap_or(Value::Null);
    let mut parts = vec![];
    if let Some(m) = v["model"]["display_name"].as_str() {
        parts.push(m.to_string());
    }
    let mut saved: Value =
        std::fs::read(limits_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::json!({}));
    let mut changed = false;
    for (k, label) in [("five_hour", "5 h"), ("seven_day", "7 d")] {
        let l = &v["rate_limits"][k];
        if let Some(p) = l["used_percentage"].as_f64() {
            parts.push(format!("{label}: {p:.0} %"));
            saved[k] = l.clone();
            changed = true;
        }
    }
    if changed {
        // Escribir y renombrar, para que el dock nunca lea un archivo a medias.
        let tmp = data_dir().join(format!("limits.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, saved.to_string()).is_ok() && std::fs::rename(&tmp, limits_path()).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{}", parts.join("  ·  "));
}

/// Cómo ejecutar Claude Code: el instalador propio o el de npm.
fn command() -> Option<Vec<String>> {
    let native = home().join(".local\\bin\\claude.exe");
    if native.exists() {
        return Some(vec![native.to_string_lossy().into()]);
    }
    let npm = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("npm\\claude.cmd");
    npm.exists().then(|| vec!["cmd".into(), "/c".into(), npm.to_string_lossy().into()])
}

pub fn installed() -> bool {
    command().is_some() || claude_dir().join("projects").is_dir()
}

/// Abre una sesión guardada en una pestaña de Windows Terminal.
pub fn resume(s: &Session) {
    let cwd = if Path::new(&s.cwd).is_dir() { s.cwd.clone() } else { home().to_string_lossy().into() };
    run(&cwd, &["--resume", &s.id]);
}

pub fn start() {
    run(&home().to_string_lossy(), &[]);
}

fn run(cwd: &str, args: &[&str]) {
    let cmd = command().unwrap_or_else(|| vec!["claude".into()]);
    let mut c = std::process::Command::new("wt.exe");
    // Pestaña nueva en la última ventana usada, o en una nueva si no hay. En wt, ';' separa comandos.
    c.args(["-w", "0", "new-tab", "-d", &cwd.replace(';', "\\;")]);
    c.args(&cmd).args(args);
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SESSION_ID"] {
        c.env_remove(k);
    }
    if c.spawn().is_err() {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(&cmd[0])
            .args(&cmd[1..])
            .args(args)
            .current_dir(cwd)
            .creation_flags(0x10) // CREATE_NEW_CONSOLE
            .spawn();
    }
}

pub fn human(n: u64) -> String {
    let f = n as f64;
    let s = if n >= 10_000_000 {
        format!("{:.0} M", f / 1e6)
    } else if n >= 1_000_000 {
        format!("{:.1} M", f / 1e6)
    } else if n >= 1_000 {
        format!("{:.0} k", f / 1e3)
    } else {
        n.to_string()
    };
    s.replace('.', t!("decimal"))
}

pub fn ago(ts: i64) -> String {
    let d = (Local::now().timestamp() - ts).max(0);
    match d {
        0..=59 => t!("ago_now").into(),
        60..=3599 => t!("ago_min", d / 60),
        3600..=86399 => t!("ago_hours", d / 3600),
        _ => t!("ago_days", d / 86400),
    }
}
