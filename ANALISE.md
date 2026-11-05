# Analise de viabilidade: port do mide/mide-ui de Wayland para X11

## Resumo da arquitetura atual

O projeto é um compositor Wayland completo escrito em Rust, dividido em:

- **mide** — o compositor/DE propriamente dito. Abre um socket Wayland (mide-0), aceita clientes, gerencia janelas, input, renderizacao, sessao, bloqueio de tela, etc.
- **mide-ui** — o framework de apps nativos. Cria janelas, camadas e surfaces que se conectam ao compositor do mide via Wayland.

Ambos estao profundamente acoplados ao protocolo Wayland e à biblioteca Smithay (versao 0.7.0).

## Onde o Wayland esta enraizado (arquivos-chave)

### No compositor mide (servidor Wayland)

| Arquivo | O que faz | Dependencia Wayland |
|---------|-----------|---------------------|
| src/compositor/main.rs | Ponto de entrada; abre o socket Wayland mide-0, aceita clientes, roda o event loop | smithay::wayland::socket::ListeningSocketSource, Display<State> |
| src/compositor/state.rs | Estado global e handlers de todos os protocolos Wayland | delegate_compositor!, delegate_xdg_shell!, delegate_seat!, delegate_shm!, delegate_layer_shell!, delegate_output!, xdg_shell, wlr_layer_shell, wl_seat, wl_output, shm, data_device, session_lock, idle_notify, xdg_activation, viewporter, cursor_shape, fractional_scale, text_input, input_method, etc. |
| src/compositor/wm.rs | Politica de janelas (posicao, maximizar, minimizar, tile, foco) | smithay::desktop::{Space, Window}, ToplevelSurface, XdgState, wl_surface |
| src/compositor/render.rs | Renderizacao da cena (janelas, vidro, blur, papel de parede) | GlesRenderer, WaylandSurfaceRenderElement, smithay::backend::renderer::gles |
| src/compositor/backend_winit.rs | Backend de desenvolvimento (janela winit dentro do desktop atual) | smithay::backend::winit, GlesRenderer, Output |
| src/compositor/backend_udev.rs | Backend DRM (direto na tela) | smithay::backend::drm, gbm, libinput, libseat |
| src/compositor/xwayland.rs | XWayland para rodar apps X11 dentro do Wayland | Inicia xwayland-satellite |

### No framework mide-ui (cliente Wayland)

| Arquivo | O que faz | Dependencia Wayland |
|---------|-----------|---------------------|
| src/kit/app.rs | run() — abre janela, roda o event loop do app | smithay_client_toolkit::{Connection, XdgShell, LayerShell, SessionLock, Shm, Seat, OutputState, ...}, wl_surface, wl_shm, xdg_shell, wlr_layer_shell, text_input_v3, fractional_scale, viewporter |
| src/kit/ui.rs | UI imediato (estilo egui) | Desenha em tiny_skia::Pixmap, envia via wl_shm buffers |
| src/ui/draw.rs | Formas e cores para desenhar | tiny_skia (independente de Wayland) |

## O que precisaria ser reescrito para X11

Portar para X11 nao e trocar um backend por outro dentro do Smithay — o Smithay nao tem suporte a X11 como servidor de exibicao (compositor). Ele tem backends DRM, winit e headless, mas nenhum para atuar como servidor X11.

O que seria afetado, praticamente tudo:

### 1. Protocolo do servidor (compositor)

O mide fala Wayland com os clientes (xdg-shell, layer-shell, seat, output, shm, etc.). No X11, o protocolo e totalmente diferente:

- Nao ha wl_surface / xdg_toplevel — janelas X11 usam CreateWindow, ChangeWindowAttributes, MapWindow, etc.
- Nao ha wl_shm buffers — usariam X11 pixmaps/ximages ou SHM via X11 (XShm)
- Nao ha wlr_layer_shell — painéis (barra, dock) usariam _NET_WM_STRUT / _NET_WM_WINDOW_TYPE_DOCK e reparenting
- Nao ha session_lock (tela de bloqueio) — precisaria de um mecanismo diferente ou seria descartado
- Toda a camada de delegate_*! do Smithay e os handlers de protocolo em state.rs seriam inutilizaveis

### 2. Renderizacao

A cena e desenhada com GlesRenderer (OpenGL ES) e elementos WaylandSurfaceRenderElement, que esperam buffers de superficie Wayland. No X11, precisaria:

- Criar janelas X11 (via x11rb ou raw-window-handle + XCB)
- Renderizar com OpenGL sobre X11 (GLX/EGL) ou usar XRender/cairo
- Substituir todo o pipeline de render_elements_from_surface_tree, Surface=WaylandSurfaceRenderElement, etc.

### 3. Gerenciamento de janelas (wm.rs)

Todo o wm.rs opera sobre smithay::desktop::{Space, Window, ToplevelSurface} e estados XdgState (maximized, tiled, activated, fullscreen). No X11:

- Maximizar/tile usa _NET_WM_STATE, _NET_WM_MOVERESIZE
- Foco usa XSetInputFocus
- Nao ha conceito equivalente direto a xdg-shell configure/send_configure
- Todo o wm.rs teria que ser reescrito do zero

### 4. Input

O input usa smithay::input::{Seat, SeatHandler} com teclado, pointer e touch via Wayland. No X11:

- Teclado via X11 keymap/XKB (ou xkbcommon ligado ao X11)
- Pointer via XMotion, XButtonPress, etc.
- Touch via XInput2
- O input.rs do compositor teria que ser reescrito

### 5. Framework mide-ui (cliente)

O mide-ui se conecta a um servidor Wayland via smithay-client-toolkit. Para X11, precisaria de um toolkit de cliente X11 (ex. x11rb, xcursor, etc.) e reescrever:

- run() — Connection::connect_to_env() -> conexao X11 (XOpenDisplay)
- Janelas via xdg-shell -> CreateWindow / XCreateSimpleWindow
- Camadas via wlr-layer-shell -> _NET_WM_WINDOW_TYPE_DOCK + _NET_WM_STRUT_PARTIAL
- Tela de bloqueio via session_lock -> sem equivalente direto
- Buffers wl_shm -> X11 XShmPixmap ou XImage
- wl_seat / teclado / pointer -> eventos X11

### 6. Funcionalidades especificas do Wayland que nao existem no X11

- xdg-activation (pedidos de trazer janela para frente)
- ext-session-lock-v1 (tela de bloqueio do protocolo)
- wlr-screencopy / xdg-output / wp_viewporter / fractional-scale — alguns tem equivalentes X11 (XFixes, XRandR), mas exigem reescrita
- linux-dmabuf (buffers GPU zero-copia) — sem equivalente simples no X11
- idle-inhibit (impedir tela de apagar) — existe no X11 (XSS XResetScreenSaver), mas e diferente

## Veredito sobre viabilidade

E possivel em principio, mas nao e um "port" simples — e praticamente uma reescrita do compositor e do framework do zero.

| Aspecto | Grau de acoplamento ao Wayland | Esforco para X11 |
|---------|-------------------------------|------------------|
| Event loop / socket do compositor | Critico | Muito alto |
| Gerenciador de janelas (wm.rs) | Critico | Muito alto |
| Renderizacao (render.rs, GLES + Wayland surfaces) | Critico | Muito alto |
| Input (input.rs, Seat) | Critico | Alto |
| Backend winit / DRM | Alto | Medio-Alto |
| Framework mide-ui (cliente) | Critico | Muito alto |
| Logica de apps (barra, dock, launcher, editor, terminal) | Medio | Medio (adaptacoes de IPC, D-Bus, etc.) |
| Desenho de UI (tiny_skia, ui.rs, draw.rs) | Baixo | Baixo (pode ser reutilizado) |

O Smithay nao oferece um caminho de migracao para X11 como servidor. O backend_winit ja roda dentro de uma janela do sistema anfitriao (que pode ser X11 ou Wayland), mas isso e o mide rodando como cliente de outro compositor, nao como servidor X11 proprio.

### Recomendacao

Se o objetivo e rodar o mide (ou apps mide-ui) em um ambiente X11, alternativas mais realistas seriam:

1. Rodar o mide como cliente dentro de um servidor X11 via XWayland — o mide ja suporta XWayland para apps X11, mas nao o inverso.
2. Rodar o mide dentro de uma janela winit (ja suportado via MIDE_BACKEND=winit) — funciona num desktop X11 existente, mas o mide continua sendo um compositor Wayland, nao um gerenciador de janelas X11.
3. Reescrever do zero um compositor X11 reutilizando so a logica de UI (tiny_skia, ui.rs, draw.rs, theme.rs) e a politica de janelas de wm.rs como referencia.

Ainda nao vou gerar codigo — so quando o usuario mandar.




## Analise detalhada: input.rs, decorations.rs e IPC entre mide e mide-ui

### input.rs — Sistema de input do compositor

#### O que faz
Trata todos os eventos de entrada (teclado, ponteiro, touchpad, tela de toque, gestos) vindos do backend (winit hoje, libinput no DRM), repassando para os clientes Wayland ou consumindo internamente (atalhos, arrasto de janelas, redimensionamento, foco).

#### Dependencias Wayland / Smithay críticas

| Trecho | Uso | Por que e Wayland-especifico |
|--------|-----|------------------------------|
| `smithay::backend::input::{InputBackend, InputEvent, ...}` | Tipagem de eventos | `InputBackend` e o trait dos backends de input do Smithay (evdev/libinput). No X11 usaria XCB/Xlib, nao esse trait. |
| `smithay::desktop::{Space, Window, WindowSurfaceType}` | Espaco de janelas, busca de superficie sob o ponteiro | `Space` e `Window` sao tipos do Smithay para composicao Wayland. |
| `smithay::input::{keyboard::FilterResult, pointer::{AxisFrame, ButtonEvent, MotionEvent}}` | Filtro de teclas, eventos de pointer | `FilterResult::Intercept/Forward` e do xkbcommon+Smithay. `ButtonEvent`, `MotionEvent` sao do Smithay. |
| `smithay::reexports::wayland_server::protocol::wl_surface::WlSurface` | Identificacao de superficies | `WlSurface` e um recurso Wayland. No X11 seria `Window` (XID). |
| `smithay::wayland::shell::xdg::ToplevelSurface` | Janelas xdg-shell | Protocolo Wayland. |
| `smithay::input::keyboard::Keycode`, `xkbcommon::xkb::Keysym` | Mapeamento de teclas | O xkbcommon recebe keycodes do teclado Wayland (via libinput). No X11 viriam do X server. |
| `state.seat.get_keyboard()`, `seat.get_pointer()` | Assento (seat) | `Seat` do Smithay e um conceito Wayland de assento de input. |
| `pointer.motion(state, under, &MotionEvent {...})` | Envia movimento ao cliente | A `pointer` e um `WlPointer` Wayland; o cliente recebe o evento via protocolo. |
| `keyboard.input::<Option<Action>, _>(...)` com closure | Filtro de teclado via xkb | A closure recebe `mods` e `keysym` e retorna `FilterResult`. Isso e do input do Smithay. |
| `SERIAL_COUNTER.next_serial()` | Serials Wayland | Serials sao especificos do protocolo Wayland. |
| `cursor_status: CursorImageStatus` | Forma do cursor | E um tipo do Smithay; o backend DRM/winit traduz. No X11 voce definiria o cursor via X11 (`XDefineCursor`). |

#### O que seria reescrito para X11
- **Todo o fluxo de eventos**: `handle_event_in` faria match em eventos X11 (`KeyPress`, `KeyRelease`, `MotionNotify`, `ButtonPress`, `ButtonRelease`, `EnterNotify`, `LeaveNotify`, `FocusIn`, `FocusOut`) em vez de `InputEvent<B>` do Smithay.
- **Foco do teclado**: hoje usa `seat.get_keyboard().set_focus(state, surface, serial)`. No X11 seria `XSetInputFocus(display, window, revert_to, time)`.
- **Ponteiro sob janela**: `pointer_target()` usa `surface_under(state, pos)` que consulta o `Space` do Smithay. No X11 voce faria `XQueryPointer` / `XTranslateCoordinates` para achar a janela sob o cursor.
- **Arrasto e redimensionamento**: hoje usa `move_grab`, `resize_grab` com `surface.send_configure()`. No X11 voce usaria `XGrabPointer`, `XSendEvent` com `_NET_WM_MOVERESIZE`, ou manipulava `XMotionNotify` diretamente.
- **Teclas estilo Mac**: a lógica de `mac_map` e `mac_app_combo` e independente de protocolo, mas a leitura do keycode evdev vem do backend de input. No X11 voce leria keycodes X11 e traduziria via xkbcommon.
- **Gestos de touchpad**: hoje vem de `InputEvent::GestureSwipe*` (libinput). No X11 viriam de `XInput2` (`XIGestureBegin/Update/End`) ou seriam ignorados/simplificados.

---

### decorations.rs — Barra de titulo e decoracao de servidor

#### O que faz
Desenha a barra de titulo (com os tres botoes estilo macOS: fechar, minimizar, maximizar), cantos arredondados, sombras de janela, fundo do desktop com sombra combinada, e elementos de vidro. Tudo e feito com shaders GLSL compilados via `GlesRenderer` do Smithay.

#### Dependencias Wayland / Smithay críticas

| Trecho | Uso | Por que e Wayland-especifico |
|--------|-----|------------------------------|
| `smithay::backend::renderer::gles::{GlesRenderer, GlesPixelProgram, GlesTexProgram, PixelShaderElement, Uniform, ...}` | Renderizacao GLSL | `GlesRenderer` e o renderizador OpenGL ES do Smithay. No X11 voce precisaria de GLX/EGL sobre X11, ou outro renderer (cairo, skia, soft). |
| `smithay::backend::renderer::element::PixelShaderElement` | Elementos de desenho | Esse tipo pertence ao Smithay; seus elementos sao renderizados pelo `GlesRenderer`. |
| `shaders.compile(renderer)` | Compila shaders na inicializacao | Depende de `GlesRenderer`. |
| `Rect = Rectangle<i32, Logical>` | Geometria | `Rectangle` do Smithay; independente de protocolo, mas usado em conjunto com `Window` e `Space`. |
| `BAR_HEIGHT`, `CORNER_RADIUS`, `BUTTON_SIZE` | Constantes de layout | Independente de protocolo. |
| `Shaders { rounded, gradient, desktop, clip_tex, outline, glyph, glass, window_shadow }` | Programas de shader | Todos compilados com `GlesRenderer::compile_custom_pixel_shader`. No X11 voce recomilaria para GLX ou usaria outra pipeline. |
| `pixel(...)`, `rounded(...)`, `gradient(...)` | Cria elementos de shader | Retorna `PixelShaderElement`, que so faz sentido no pipeline GLES do Smithay. |
| `bar_elements(...) -> Vec<PixelShaderElement>` | Monta a lista de elementos da barra | Cada elemento e um shader element do Smithay. |
| `window_shadow_element(...)`, `desktop_element(...)` | Sombras | Mesma dependencia de renderer GLES. |
| `clip_program() -> GlesTexProgram` | Programa de textura com recorte | Usado em `render.rs` para desenhar o conteúdo da janela com recorte arredondado. |

#### O que seria reescrito para X11
- **Renderer**: substituir `GlesRenderer` por algo que funcione sobre X11 (GLX, EGL-over-X11, ou renderizacao por software com cairo/skia). Todos os `PixelShaderElement` deixariam de existir.
- **Shaders GLSL**: o codigo GLSL em si (`ROUNDED_RECT_SRC`, `GRADIENT_RECT_SRC`, `SHADOW_GLSL`, `GLYPH_SRC`, `GLASS_SRC`, `WINDOW_SHADOW_SRC`) poderia ser reutilizado se voce mantiver OpenGL sobre X11 (via GLX/EGL). Se mudar para Vulkan, software rendering ou outro, teria que reescrever.
- **Elementos de desenho**: `bar_elements`, `outline_element`, `stroke_element`, `window_shadow_element` retornariam tipos do novo renderer, nao `PixelShaderElement`.
- **`clip_program()`**: usada em `render.rs` para recortar o conteúdo da janela. No X11, o recorte seria feito com mascaras X11 (XShape, XRender) ou scissor do GL.

**Pontos positivos**: a lógica geometrica (`bar_rect`, `button_rects`, `button_at`, `resize_edges_at`, `Edges`) e totalmente independente de Wayland e pode ser reaproveitada tal qual. As constantes de cor e layout tambem.

---

### IPC entre o mide e o mide-ui

#### Como funciona hoje
O mide expõe um **socket Unix de controle** (`$XDG_RUNTIME_DIR/mide-0.ctl`, ao lado do socket Wayland `mide-0`). O mide-ui se conecta a ele via `UnixStream` e envia comandos em texto, recebendo linhas de resposta terminadas por `end`.

#### Lado servidor: `mide/src/compositor/control.rs`
- Abre um `UnixListener` no path `{XDG_RUNTIME_DIR}/{socket_name}.ctl`.
- Registra no event loop do Smithay (`calloop::Generic`) para aceitar conexoes.
- Cada conexao lê uma linha, chama `handle(state, command)`, escreve a resposta e `end\n`.
- Comandos suportados: `list`, `windows`, `activate`, `focus`, `close`, `hide`, `minimize`, `launching`, `preview`, `search`, `launcher`, `osk`, `glass`, `window_style`, `workarea`, `dock_covered`, `outputs`, `screenshot`, `record`, `copy`, `files-copy`, `files-paste`, `bindings`, `shortcuts`, `reload`, `quit`, `restart`, `keys`, `bar_request`, `icons`, `mods`, `layout`, `appmenu`, `tablet_mode`, `tablet_large`, `orientation_sensor`, `osk_open`, `game_mode`, `features`, `reveal`, `fullscreen`, `window`, `force_quit`.
- Muitos comandos acessam `state.space.elements()`, `state.seat.get_keyboard()`, `state.tiled`, `state.fullscreen`, `state.minimized` — todos sao estruturas Wayland/Smithay.

#### Lado cliente: `mide-ui/src/platform/control_client.rs`
- `control_path()`: monta o caminho a partir de `XDG_RUNTIME_DIR` e `WAYLAND_DISPLAY`.
- `ask_compositor(command)`: conecta via `UnixStream`, envia a linha, le até `end`.
- `Glass`: envia pedidos de vidro (`glass <namespace> <radius>:<x>,<y>,<w>,<h> ...`) numa thread dedicada, so o pedido mais recente vale.
- `compositor_has(name)`: pergunta `features` (ex. `child_glass`).
- `panel_glass()`: lê `panel_glass` do settings file se `on_mide()`.
- `on_mide()`: tenta conectar no socket de controle para saber se esta rodando dentro do mide.

#### O que seria afetado no port para X11

| Item | Situacao atual | Impacto no X11 |
|------|---------------|----------------|
| Socket de controle Unix | `{XDG_RUNTIME_DIR}/mide-0.ctl` ao lado do socket Wayland | O mecanismo Unix socket pode ser mantido tal qual (nao e Wayland-specific). O path poderia nao incluir `WAYLAND_DISPLAY`. |
| `WAYLAND_DISPLAY` | Usado para montar o path do socket de controle | No X11 voce usaria `DISPLAY` ou um path fixo/outra variavel de ambiente. |
| Comandos `list`, `windows`, `activate`, etc. | Acessam `state.space`, `Window`, `ToplevelSurface`, `wl_surface`, `XdgToplevelSurfaceData` | Todo esse estado e Wayland/Smithay. Em X11 voce teria uma lista de janelas X11 (`Window` XIDs), e os comandos operariam sobre elas. |
| `identity(window)` | Lê `app_id` e `title` do `XdgToplevelSurfaceData` via `with_states` | Em X11 voce leria `_NET_WM_NAME`, `WM_CLASS` (via X11 properties). |
| `focus_window_id`, `activate` | Usam `state.space.raise_element`, `crate::input::focus_window` | Em X11 seriam `XRaiseWindow`, `XSetInputFocus`. |
| `kill` (force_quit) | Pega o PID via `wl_surface.client().get_credentials()` | Em X11 voce pegaria o PID via propriedade `_NET_WM_PID` da janela. |
| `glass` | Armazena regioes por namespace no `state.glass`, usadas no render | O mecanismo de vidro pode ser mantido, mas a renderizacao do vidro (blur) depende do pipeline GLES. |
| `window_style app:<app_id> radius=N` | Armazena em `state.window_radius`, usado no render | Pode ser mantido, mas o desenho do raio depende do renderer. |
| `screenshot` | Adiciona a `state.screenshot_requests`, servido no `render.rs` via `GlesRenderer` | A captura em si pode ser feita com X11 (`XGetImage`, `XShmGetImage`), mas o pipeline de salvar PNG seria reescrito. |
| `keys <combo>` | Usa `crate::input::send_combo` que simula teclas evdev no seat do Smithay | Em X11 seria `XTestFakeKeyEvent` ou `XSendEvent`. |

#### Acoplamento
O **mecanismo de IPC** (Unix socket + protocolo de texto linha a linha) e **independente de Wayland** e pode ser reutilizado. O que esta acoplado e o **estado consultado e modificado** pelos comandos, que e todo Wayland/Smithay.

---

### Resumo de impacto no port

| Area | Parte reaproveitavel | Parte que deve ser reescrita | Esforço relativo |
|------|---------------------|------------------------------|------------------|
| `input.rs` | Logica de atalhos (`mac_map`, `run_action`, `switch_windows`), mapeamento de teclas estilo Mac, codigo evdev de nomes | Todo o fluxo de eventos (backend de input), seat, pointer, keyboard do Smithay, serials Wayland, envio de eventos para clientes | Alto |
| `decorations.rs` | Geometria de botoes e barra (`bar_rect`, `button_rects`, `button_at`, `resize_edges_at`, `Edges`), constantes de cor, shaders GLSL (se mantiver OpenGL sobre X11) | `GlesRenderer`, `PixelShaderElement`, `Shaders`, `clip_program`, todo o pipeline de renderizacao de decoracoes | Alto (se mudar renderer) / Medio (se manter OpenGL) |
| IPC (control.rs + control_client.rs) | Protocolo de texto via Unix socket, comando `features`, `glass`, `window_style`, `reload`, `quit`, `restart` | Todo o estado acessado pelos comandos (`state.space`, `Window`, `wl_surface`, `XdgToplevelSurfaceData`), `WAYLAND_DISPLAY` no caminho do socket | Medio-Alto |
