//! mide: Mac Inspired Desktop Environment.
//!
//! Ponto de entrada do compositor. Esta etapa abre o socket Wayland `mide-0`
//! e aceita clientes. A renderização ainda não existe.

mod activation;
mod app_menus;
mod backend_headless;
mod bar_tone;
mod backend_udev;
mod backend_winit;
mod blur;
mod clip;
mod config;
mod control;
mod control_ipc;
mod cursor;
mod decorations;
mod fullscreen;
mod dmabuf;
mod genie;
mod gesture;
mod overview;
mod input;
mod input_method;
mod lock;
mod login;
mod osd;
mod outputs;
mod record;
mod scanout;
mod screencopy;
mod selftest;
mod session;
mod shake;
mod sleep;
mod snap;
mod preview;
mod presentation;
mod render;
mod rotation;
mod state;
mod title;
mod touch;
mod wallpaper;
mod watchdog;
mod wm;
mod xwayland;

use std::{error::Error, sync::Arc, time::Duration};

use smithay::{
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        wayland_server::Display,
    },
    wayland::socket::ListeningSocketSource,
};
use state::{ClientState, State};

/// Nome do socket Wayland: `mide-0`, ou o valor de `MIDE_SOCKET` (os testes usam
/// outro nome para não interferir numa sessão do mide aberta).
pub fn socket_name() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        std::env::var("MIDE_SOCKET")
            .ok()
            .filter(|n| !n.is_empty() && !n.contains('/'))
            .unwrap_or_else(|| "mide-0".into())
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    session::capture();
    let login_mode = login::init();
    let _logging = mide::logging::init("mide", "mide=info");
    if login_mode {
        tracing::info!("modo de login: só a tela de login (greetd)");
    }

    tracing::info!(
        "mide {} iniciando no socket {}",
        env!("CARGO_PKG_VERSION"),
        socket_name()
    );

    let display: Display<State> = Display::new()?;
    let display_handle = display.handle();

    let mut event_loop: EventLoop<State> = EventLoop::try_new()?;
    let loop_handle = event_loop.handle();

    // Novos clientes entram pelo socket e recebem o estado `ClientState`.
    let socket = ListeningSocketSource::with_name(socket_name())?;
    loop_handle.insert_source(socket, |client_stream, _, state| {
        watchdog::phase("cliente novo");
        let result = state
            .display_handle
            .insert_client(client_stream, Arc::new(ClientState::default()));
        if let Err(err) = result {
            tracing::warn!("falha ao aceitar cliente: {err}");
        }
    })?;

    // Mensagens dos clientes já conectados são despachadas quando chegam.
    loop_handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state| {
            watchdog::phase("clientes");
            // SAFETY: o display não é descartado enquanto a fonte existir.
            // Um cliente que fecha a conexão de forma abrupta não pode derrubar o
            // compositor: o erro é registrado e o loop continua.
            if let Err(err) = unsafe { display.get_mut().dispatch_clients(state) } {
                tracing::warn!("erro ao despachar clientes: {err}");
            }
            // Pedido de um cliente (commit, popup, janela nova ou fechada): um quadro.
            state.wake();
            Ok(PostAction::Continue)
        },
    )?;

    // Um config.toml com erro não impede o mide de abrir: os padrões valem até o
    // arquivo ser corrigido (as Configurações regravam ele inteiro).
    let config = match config::Config::load() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!("configuração com erro, usando os padrões: {err}");
            config::Config::defaults()?
        }
    };
    tracing::info!("{} atalho(s) configurado(s)", config.bindings.len());
    tracing::info!(effects = ?config.effects, "configuração de efeitos visuais carregada");
    let mut state = State::new(display_handle, config, loop_handle.clone())?;
    // Aviso de quando cada quadro apareceu na tela (o Chrome alinha a rolagem por ele).
    presentation::init(&state.display_handle);

    // DRM: o mide direto na tela (iniciado de um console de texto). Winit: numa janela
    // dentro do desktop atual (desenvolvimento). `MIDE_BACKEND=drm|winit|headless` escolhe;
    // sem ele, DRM quando não há desktop por baixo (nem WAYLAND_DISPLAY nem DISPLAY).
    // `headless` (testes): desenha na GPU sem tela nem janela. A variável sai do
    // ambiente: os apps abertos dentro da sessão não a herdam (um mide aberto de um
    // terminal da sessão não tenta tomar a tela).
    let backend = std::env::var("MIDE_BACKEND").unwrap_or_default();
    // SAFETY: ainda não há outras threads (o laço de eventos e os apps vêm depois).
    unsafe { std::env::remove_var("MIDE_BACKEND") };
    let drm = match backend.as_str() {
        "drm" => true,
        "winit" | "headless" => false,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none(),
    };
    if backend == "headless" {
        tracing::info!("backend: sem tela (testes)");
        backend_headless::init(&loop_handle, &mut state)?;
    } else if drm {
        tracing::info!("backend: DRM (direto na tela)");
        backend_udev::init(&event_loop, &loop_handle, &mut state)?;
    } else {
        tracing::info!("backend: winit (janela no desktop atual)");
        backend_winit::init(&event_loop, &loop_handle, &mut state)?;
    }

    // Bloqueio: pelo tempo sem uso e pelos pedidos do logind, só na sessão de verdade
    // (num mide em janela, quem bloqueia é o desktop de baixo).
    state.idle_lock = drm || std::env::var_os("MIDE_LOCK_IDLE").is_some();
    if drm {
        let (sender, requests) = smithay::reexports::calloop::channel::channel::<&'static str>();
        // Canal de volta: o laço avisa a thread do logind quando a tela de bloqueio já
        // está no monitor, e ela solta o inibidor do sono (`crate::sleep`).
        let (release, released) = std::sync::mpsc::channel();
        state.sleep.set_release(release);
        loop_handle.insert_source(requests, |event, _, state: &mut State| {
            if let smithay::reexports::calloop::channel::Event::Msg(reason) = event {
                watchdog::phase("logind");
                if reason == "acordou" {
                    tracing::info!("o computador voltou da suspensão");
                    state.sleep.wake();
                    state.resumed = true;
                    state.activity();
                    state.redraw = true;
                    if let Some(waker) = &state.waker {
                        waker.ping();
                    }
                    return;
                }
                if reason == "suspender" {
                    tracing::info!("o computador vai suspender");
                    state.sleep.prepare(std::time::Instant::now());
                    // Um quadro novo em todo caso: é o vblank dele que diz que a tela de
                    // bloqueio (ou a tela parada, sem bloqueio) chegou ao monitor.
                    state.redraw = true;
                    if let Some(waker) = &state.waker {
                        waker.ping();
                    }
                    if !state.config.lock.on_suspend {
                        return;
                    }
                }
                lock::request(state, reason);
            }
        })?;
        lock::watch_logind(sender, released);
    }

    // Apps X11 dentro do mide (xwayland-satellite); encerrado junto com o mide. No
    // modo de login não há apps.
    let _xwayland = if login_mode { None } else { xwayland::start(socket_name()) };

    if let Err(err) = control::init(&loop_handle, socket_name()) {
        tracing::warn!("canal de controle indisponível: {err}");
    }

    // Modo escolhido em `[tablet] mode` (desktop ou tablet fixo); no `auto`, a chave da
    // tela manda quando ela avisar.
    touch::apply_tablet_mode(&mut state);

    if login_mode {
        // Só a tela de login: ela pede o bloqueio da tela ao abrir; sem tempo sem uso
        // para bloquear (ela já é a tela de bloqueio), mas a tela apaga sem uso.
        state.idle_lock = true;
        lock::request(&mut state, "tela de login");
        // Teclado na tela para a senha no modo tablet.
        spawn_client("mide-keyboard");
    } else {
        // Sessão de login: ambiente para o D-Bus/systemd e apps de inicialização automática.
        session::start(socket_name());

        // Área de trabalho (ícones) primeiro: fica atrás de tudo.
        spawn_client("mide-desktop");
        spawn_client("mide-dock");
        spawn_client("mide-bar");
        spawn_client("mide-notifications");
        // Teclado na tela: método de entrada da sessão, sem janela até um campo de texto
        // pedir (no modo tablet ou com a opção ligada).
        spawn_client("mide-keyboard");
        if wants_portal() {
            spawn_client("mide-portal");
        }
        if wants_polkit_agent() {
            spawn_client("mide-polkit-agent");
        }
    }

    tracing::info!("pronto. Teste com: WAYLAND_DISPLAY={} <app-wayland>", socket_name());

    let stop = event_loop.get_signal();
    watchdog::start();
    event_loop.run(Duration::from_millis(16), &mut state, |state| {
        watchdog::beat();
        watchdog::phase("enviando aos clientes");
        if let Err(err) = state.display_handle.flush_clients() {
            tracing::warn!("falha ao enviar eventos: {err}");
        }
        watchdog::phase("bloqueio e tempo sem uso");
        lock::tick(state);
        watchdog::beat();
        // Supervisão dos clientes críticos do DE (barra, dock, notificações).
        check_shell_clients(state);
        if state.quit_requested {
            stop.stop();
        }
    })?;

    let reexec = state.reexec_requested;
    // Encerra na ordem: programas do DE, clientes (o display some com o estado), a
    // tela e a sessão (o laço de eventos guarda o backend), e o XWayland.
    stop_shell();
    drop(state);
    drop(event_loop);
    drop(_xwayland);
    if reexec {
        reexec_self();
    }
    if !login_mode {
        session::stop();
    }
    Ok(())
}

/// Um cliente do DE iniciado pelo compositor, com estado de supervisão.
#[derive(Debug, Clone)]
struct ShellClient {
    /// Nome do programa (ex.: "mide-bar").
    name: String,
    /// PID do processo em execução.
    pid: u32,
    /// Número de reinícios automáticos já feitos.
    restarts: u32,
    /// Instante do último reinício (para calcular o backoff).
    last_restart: Option<std::time::Instant>,
}

/// Clientes críticos do DE: se morrerem inesperadamente, são reiniciados automaticamente.
const CRITICAL_CLIENTS: [&str; 3] = ["mide-bar", "mide-dock", "mide-notifications"];

/// Limites de backoff para reinício automático.
const MAX_RESTARTS: u32 = 5;
const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(30);
const BASE_BACKOFF: std::time::Duration = std::time::Duration::from_secs(1);

/// Programas do DE abertos pelo compositor, com estado de supervisão.
static SHELL: std::sync::Mutex<Vec<ShellClient>> = std::sync::Mutex::new(Vec::new());

/// Programas do DE que ficam sempre abertos (o launcher e o buscador abrem sob demanda).
const SHELL_CLIENTS: [&str; 5] = ["mide-desktop", "mide-dock", "mide-bar", "mide-notifications", "mide-keyboard"];

/// O `mide-portal` (Arquivos como `FileManager1` e o seletor de arquivos do portal, B25)
/// só roda na sessão do mide: num mide em janela (desenvolvimento, dentro do Cinnamon)
/// ele tiraria o "Mostrar na pasta" do gerenciador de arquivos de lá. Os testes ligam
/// com `MIDE_PORTAL_FORCE=1`, num barramento D-Bus próprio (`tests/scenario-dbus.sh`).
fn wants_portal() -> bool {
    session::active() || std::env::var("MIDE_PORTAL_FORCE").is_ok_and(|v| v == "1")
}

/// O agente do polkit (C7, senha de administrador dos apps) só roda na sessão do mide:
/// num mide em janela dentro de outro desktop, o agente de lá continua (e o registro
/// falharia). Os testes ligam com `MIDE_POLKIT_AGENT_FORCE=1`, sempre com um barramento
/// de teste em `MIDE_POLKIT_BUS` (nunca o polkit de verdade), e só em compilação de
/// desenvolvimento: na de distribuição o agente ignora o `MIDE_POLKIT_BUS` e se
/// registraria no polkit de verdade, por baixo do agente do outro desktop.
fn wants_polkit_agent() -> bool {
    session::active()
        || (cfg!(debug_assertions)
            && std::env::var("MIDE_POLKIT_AGENT_FORCE").is_ok_and(|v| v == "1")
            && std::env::var("MIDE_POLKIT_BUS").is_ok_and(|v| !v.is_empty()))
}

/// Encerra os programas do DE abertos pelo mide e espera eles saírem (até 2 s), para
/// os novos não brigarem com os antigos (o nome das notificações no D-Bus, por exemplo).
fn stop_shell() {
    stop_shell_only(None);
}

/// Encerra os programas do DE (só os de `only`, se dado) e espera eles saírem.
fn stop_shell_only(only: Option<&[&str]>) {
    let running: Vec<ShellClient> = SHELL
        .lock()
        .map(|mut s| {
            let (stop, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut *s).into_iter().partition(|c| only.is_none_or(|o| o.contains(&c.name.as_str())));
            *s = keep;
            stop
        })
        .unwrap_or_default();
    for client in &running {
        let _ = std::process::Command::new("kill").args(["-TERM", &client.pid.to_string()]).status();
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while running.iter().any(|c| std::path::Path::new(&format!("/proc/{}", c.pid)).exists())
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Reinicia barra, dock, área de trabalho e notificações com os programas atuais do
/// disco (depois de recompilar), sem mexer nas janelas abertas.
pub fn restart_shell() {
    tracing::info!("reiniciando os programas do DE");
    stop_shell();
    for name in SHELL_CLIENTS {
        spawn_client(name);
    }
    if wants_portal() {
        spawn_client("mide-portal");
    }
    if wants_polkit_agent() {
        spawn_client("mide-polkit-agent");
    }
}

/// Reinicia só os programas do DE pedidos (os que mudaram ao recompilar, pelo
/// `mide-update`), sem mexer nos outros nem nas janelas. Nomes que não são do DE
/// (apps comuns) ficam de fora: valem na próxima vez que o app abrir.
pub fn restart_shell_only(names: &[&str]) {
    let ours: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| SHELL_CLIENTS.contains(n) || (*n == "mide-portal" && wants_portal()) || (*n == "mide-polkit-agent" && wants_polkit_agent()))
        .collect();
    if ours.is_empty() {
        return;
    }
    tracing::info!("reiniciando só: {}", ours.join(", "));
    stop_shell_only(Some(&ours));
    for name in ours {
        spawn_client(name);
    }
}

/// O executável do mide no disco. Depois de recompilar, `/proc/self/exe` aponta para o
/// arquivo antigo, apagado ("... (deleted)"): o caminho certo é o mesmo, sem o sufixo.
fn exe_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let text = exe.to_string_lossy();
    Some(std::path::PathBuf::from(text.strip_suffix(" (deleted)").unwrap_or(&text).to_string()))
}

/// Troca este processo pelo mide novo (mesmo pid, mesmos argumentos): a sessão de login
/// continua. A sessão passa adiante sem repetir os apps automáticos.
fn reexec_self() {
    use std::os::unix::process::CommandExt;
    let Some(exe) = exe_path() else {
        tracing::warn!("reiniciar: executável do mide não encontrado");
        return;
    };
    tracing::info!("reiniciando: {}", exe.display());
    let mut command = std::process::Command::new(&exe);
    command.args(std::env::args_os().skip(1));
    if session::active() {
        command.env("MIDE_SESSION", "1").env("MIDE_AUTOSTART", session::started_list());
    }
    let err = command.exec();
    tracing::warn!("reiniciar: falhou ({err})");
}

/// Inicia um cliente do próprio DE (dock, barra) conectado a este mide. Procura o
/// programa ao lado do executável do mide, e depois no PATH.
/// Ambiente dos programas abertos pelo mide: o socket do mide, a pasta dos
/// programas do mide no PATH (para `mide-settings` e afins funcionarem pelo nome) e
/// a pasta de dados do mide em `XDG_DATA_DIRS` (os `.desktop` dele aparecem no
/// launcher e na dock). Em desenvolvimento, os dados ficam em `data/` no projeto.
pub fn child_env(command: &mut std::process::Command) {
    command.env("WAYLAND_DISPLAY", socket_name());
    // Apps X11 abrem dentro do mide (XWayland), e não no desktop por baixo.
    if let Some(display) = xwayland::display() {
        command.env("DISPLAY", display);
    }
    // Tamanho do ponteiro das Configurações também nos apps (GTK, Qt, X11).
    if let Some(size) = cursor::session_size() {
        command.env("XCURSOR_SIZE", size.to_string());
    }
    let Some(bin_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) else {
        return;
    };
    let path = std::env::var("PATH").unwrap_or_default();
    command.env("PATH", format!("{}:{path}", bin_dir.display()));
    if let Some(dirs) = data_dirs() {
        command.env("XDG_DATA_DIRS", dirs);
    }
}

/// `XDG_DATA_DIRS` com a pasta de dados do mide na frente (os `.desktop` dele e a
/// configuração dos portais). Em desenvolvimento, `data/` no projeto.
pub fn data_dirs() -> Option<String> {
    let data_dir = mide_data_dir()?;
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    Some(format!("{}:{dirs}", data_dir.display()))
}

/// Pasta de dados do mide (`.desktop`, portais): `MIDE_DATA_DIR`, `data/` do projeto
/// (desenvolvimento) ou `share/mide` da instalação. A tela de login instala os programas
/// em `/usr/local/lib/mide-login` (atalhos em `/usr/local/bin`), e os dados em
/// `/usr/local/share/mide`: sem esse caminho os apps do mide somem do launcher.
pub fn mide_data_dir() -> Option<std::path::PathBuf> {
    let bin_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    std::env::var_os("MIDE_DATA_DIR")
        .map(std::path::PathBuf::from)
        .into_iter()
        .chain([bin_dir.join("../../data"), bin_dir.join("../share/mide"), std::path::PathBuf::from("/usr/local/share/mide")])
        .find(|d| d.join("applications").is_dir())?
        .canonicalize()
        .ok()
}

/// Verifica se `name` é um cliente crítico do DE (deve ser reiniciado se morrer).
fn is_critical_client(name: &str) -> bool {
    CRITICAL_CLIENTS.iter().any(|&c| c == name)
}

/// Calcula o atraso de backoff exponencial para reinício.
/// `restarts` é o número de reinícios já feitos; retorna o atraso antes do próximo.
fn backoff_delay(restarts: u32) -> std::time::Duration {
    // Backoff exponencial: 1s, 2s, 4s, 8s, 16s, limitado a ~60s.
    let exp = restarts.min(6);
    BASE_BACKOFF * (2_u32.pow(exp) as u32)
}

/// Verifica clientes do DE que morreram e reinicia os críticos automaticamente.
/// Chamado a cada iteração do event loop principal.
fn check_shell_clients(state: &crate::state::State) {
    if state.quit_requested {
        return;
    }
    let dead_critical: Vec<String> = {
        let shell = SHELL.lock().unwrap();
        CRITICAL_CLIENTS.iter().filter_map(|&name| {
            if !shell.iter().any(|c| c.name == name) {
                Some(name.to_string())
            } else {
                None
            }
        }).collect()
    };
    for name in dead_critical {
        // Verifica se há um registro antigo deste nome para calcular o backoff.
        let (restarts, last_restart) = {
            let shell = SHELL.lock().unwrap();
            shell.iter()
                .find(|c| c.name == name)
                .map(|c| (c.restarts, c.last_restart))
                .unwrap_or((0, None))
        };
        if restarts >= MAX_RESTARTS {
            tracing::warn!("{name}: limite máximo de {MAX_RESTARTS} reinícios atingido, não reiniciando");
            continue;
        }
        if let Some(at) = last_restart {
            if at.elapsed() < RESTART_WINDOW {
                let delay = backoff_delay(restarts);
                if at.elapsed() < delay {
                    tracing::debug!("{name}: aguardando backoff de {:.0}s antes de reiniciar", delay.as_secs_f32());
                    continue;
                }
            }
        }
        tracing::info!("{name}: reiniciando automaticamente (supervisão)");
        if let Ok(mut shell) = SHELL.lock() {
            // Remove qualquer entrada órfã deste nome antes de adicionar o novo.
            shell.retain(|c| c.name != name);
            shell.push(ShellClient {
                name: name.clone(),
                pid: 0, // será preenchido após o spawn
                restarts: restarts + 1,
                last_restart: Some(std::time::Instant::now()),
            });
        }
        spawn_client(&name);
    }
}

pub fn spawn_client(name: &str) {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|path| path.exists());
    let program = sibling.unwrap_or_else(|| name.into());
    let mut command = std::process::Command::new(&program);
    child_env(&mut command);
    match command.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            let critical = is_critical_client(name);
            if let Ok(mut shell) = SHELL.lock() {
                // Se existe uma entrada com pid 0 (criada por check_shell_clients), atualiza.
                if let Some(client) = shell.iter_mut().find(|c| c.name == name && c.pid == 0) {
                    client.pid = pid;
                } else {
                    shell.push(ShellClient { name: name.to_string(), pid, restarts: 0, last_restart: None });
                }
            }
            let name_for_thread = name.to_string();
            std::thread::spawn(move || {
                let _ = child.wait();
                if let Ok(mut shell) = SHELL.lock() {
                    shell.retain(|c| c.pid != pid);
                }
                let _ = tracing::debug!("{name_for_thread}: processo terminou");
            });
            tracing::info!("{name} iniciado (pid {pid}{})", if critical { ", crítico" } else { "" });
        }
        Err(err) => tracing::warn!(
            "{name} não iniciado ({}): {err}. Rode `cargo build` para gerar os programas",
            program.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_delay_cresce_exponencialmente() {
        let d0 = backoff_delay(0);
        let d1 = backoff_delay(1);
        let d2 = backoff_delay(2);
        let d3 = backoff_delay(3);
        assert!(d0 > std::time::Duration::ZERO);
        assert_eq!(d1, d0 * 2);
        assert_eq!(d2, d0 * 4);
        assert_eq!(d3, d0 * 8);
        // Limite em 6 (64x).
        let d6 = backoff_delay(6);
        let d100 = backoff_delay(100);
        assert_eq!(d6, d100);
    }

    #[test]
    fn clientes_criticos_sao_reconhecidos() {
        assert!(is_critical_client("mide-bar"));
        assert!(is_critical_client("mide-dock"));
        assert!(is_critical_client("mide-notifications"));
        assert!(!is_critical_client("mide-desktop"));
        assert!(!is_critical_client("mide-keyboard"));
        assert!(!is_critical_client("mide-settings"));
    }

    #[test]
    fn backoff_respeita_janela_de_tempo() {
        // 0 restarts = 1s, 1 restart = 2s, etc.
        assert_eq!(backoff_delay(0), BASE_BACKOFF);
        assert_eq!(backoff_delay(1), BASE_BACKOFF * 2);
        assert_eq!(backoff_delay(2), BASE_BACKOFF * 4);
    }

    #[test]
    fn shell_client_campos_estao_corretos() {
        let client = ShellClient {
            name: "mide-bar".to_string(),
            pid: 1234,
            restarts: 2,
            last_restart: Some(std::time::Instant::now()),
        };
        assert_eq!(client.name, "mide-bar");
        assert_eq!(client.pid, 1234);
        assert_eq!(client.restarts, 2);
        assert!(client.last_restart.is_some());
    }

    #[test]
    fn backoff_respeita_teto_de_restarts() {
        // Abaixo do teto: backoff cresce exponencialmente.
        assert_eq!(backoff_delay(0), BASE_BACKOFF);
        assert_eq!(backoff_delay(1), BASE_BACKOFF * 2);
        assert_eq!(backoff_delay(2), BASE_BACKOFF * 4);
        assert_eq!(backoff_delay(3), BASE_BACKOFF * 8);
        assert_eq!(backoff_delay(4), BASE_BACKOFF * 16);
        // MAX_RESTARTS = 5: ainda abaixo do limite interno de 6.
        assert_eq!(backoff_delay(MAX_RESTARTS), BASE_BACKOFF * 32);
        // Acima de 6: limitado a 64x.
        assert_eq!(backoff_delay(6), BASE_BACKOFF * 64);
        assert_eq!(backoff_delay(1000), BASE_BACKOFF * 64);
    }
}
