# Andamento do Port Wayland -> X11 (mide / mide-ui)

## Status geral

O projeto `mide` (compositor/DE) e `mide-ui` (framework de apps nativos) rodam originalmente sobre
Wayland, usando a biblioteca Smithay (servidor) e smithay-client-toolkit (cliente). O objetivo deste
port e fazer o mide funcionar como servidor de exibicao X11.

Todos os repositorios estao no branch `port-x11`. O codigo original (Wayland) esta preservado no
branch `master`/`main` de cada repo.

| Repositorio | Branch | Status |
|-------------|--------|--------|
| /home/logan/Downloads/src/mide | port-x11 | Ativo |
| /home/logan/Downloads/src/mide/mide | port-x11 | Ativo |
| /home/logan/Downloads/src/mide/mide-ui | port-x11 | Aguardando alteracoes |

---

## Fases completadas

### Fase 1: Backend X11 basico integrado

**Arquivo:** `mide/src/compositor/x11_backend.rs`

O que foi feito:
- Conexao X11 via `x11rb::RustConnection::connect()`
- Cria janela de composicao X11 (cobre toda a tela)
- Registra atoms: `WM_DELETE_WINDOW`, `_NET_WM_PID`, `_NET_WM_NAME`
- Integra com o event loop `calloop` (mesmo usado pelo Smithay) para despachar eventos X11
- Despacha eventos: KeyPress, KeyRelease, ButtonPress, ButtonRelease, MotionNotify, Expose, ConfigureNotify, DestroyNotify, ClientMessage

**Arquivo:** `mide/src/compositor/x11_render.rs`

- Estrutura `X11Render` com contexto associado a janela X11, buffer de pixels RGB e GC

**Arquivo:** `mide/src/compositor/main.rs` (modificado)

- Adicionado `mod x11_backend;` e `mod x11_render;`
- Suporte a `MIDE_BACKEND=x11` para selecionar o backend X11
- `drm` movido para fora do `match` para ser usado como fallback

**Arquivo:** `mide/Cargo.toml` (modificado)

- Adicionado `glow = "0.12"` (ainda nao usado)
- Adicionado `raw-window-handle = "0.5"` (ainda nao usado)

### Fase 2: Renderizacao X11 integrada

**Arquivo:** `mide/src/compositor/x11_render.rs` (atualizado)

- `X11Render::new()` cria um GC X11 e aloca buffer de pixels RGB
- `draw_frame()` preenche o buffer com uma cor solida
- `resize()` redimensiona o buffer quando a janela muda

### Fase 3: Renderizacao X11 com XPutImage (60 FPS)

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- Timer de renderizacao disparando a cada 16 ms (~60 FPS)
- Usa `XPutImage` para copiar pixels RGB do buffer para a janela X11
- Cor do fundo varia suavemente ao longo do tempo (senoidal) para confirmar que a renderizacao esta funcionando
- `X11Render` compartilhado via `Arc<Mutex<X11Render>>` entre o event loop de eventos X11 e o timer de renderizacao

**Arquivo:** `mide/src/compositor/x11_render.rs` (atualizado)

- `draw_frame()` implementa `XPutImage` com formato `Z_PIXMAP` e profundidade 24 (RGB)
- Preenche o buffer com a cor especificada antes de copiar para a janela

### Fase 4: Cena de renderizacao X11 integrada ao backend

**Arquivo:** `mide/src/compositor/x11_scene.rs` (novo)

- `X11Scene` gerencia janelas X11 clientes (add_window, remove_window, update_window)
- `draw_frame()` desenha fundo e itera sobre janelas registradas
- Integra com `X11Render` via `Arc<Mutex<>>`

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- Campo `scene: Arc<Mutex<X11Scene>>` adicionado ao `X11Backend`
- Timer de renderizacao agora chama `scene.draw_frame()` em vez de cor solida

**Arquivo:** `mide/src/compositor/main.rs` (modificado)

- Adicionado `mod x11_scene;`

### Fase 5: Suporte inicial a janelas X11 clientes

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- Seleciona `SubstructureRedirect` e `SubstructureNotify` na janela raiz para
  atuar como window manager (com aviso caso outro WM ja esteja ativo)
- `MapRequest`: `adopt_window()` reparenta a janela cliente sob a janela de
  composicao, registra na cena e mapeia
- `ConfigureRequest`: repassa geometria para a janela cliente
- `UnmapNotify` / `DestroyNotify`: atualizam/removem a janela da cena
- `X11Scene::set_mapped()` adicionado

Observacao: como as janelas clientes sao reparentadas sob a janela de
composicao, o servidor X ja as desenha por cima do fundo renderizado via
`XPutImage`.

### Fase 6: Foco de entrada para janelas X11 clientes

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- Foca a janela cliente sob o ponteiro em `ButtonPress`/`EnterNotify` com
  subjanela, via `XSetInputFocus`
- Foca automaticamente a janela recem-adotada em `adopt_window()`

### Fase 7: Redimensionamento da saida X11

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- `ConfigureNotify` da janela de composicao chama `X11Render::resize` e
  atualiza as dimensoes da saida na cena
- `ConfigureNotify` de janelas clientes atualiza a geometria na cena

**Arquivo:** `mide/src/compositor/x11_scene.rs` (atualizado)

- Novos campos `output_width`/`output_height` e metodo `set_output_size()`

### Fase 8: XWayland desativado no backend X11

**Arquivo:** `mide/src/compositor/main.rs` (atualizado)

- Detecta `MIDE_BACKEND=x11` antes de remover a variavel do ambiente
- Nao inicia `xwayland::start()` nesse backend: os apps X11 usam o proprio
  servidor X onde o mide esta rodando

### Teste de integracao (Xvfb :99)

Executado num display virtual isolado (`Xvfb :99 -screen 0 1024x768x24`),
com um `xterm` aberto em seguida:

- Backend X11 inicializou a janela de composicao 1024x768
- O `xterm` gerou `MapRequest` e foi adotado: `janela X11 ... adotada (244x160)`
- `xwininfo` confirmou que a janela do mide e o unico filho da raiz, com o
  `xterm` reparentado dentro dela

### Fase 9: Posicionamento em cascata

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- `adopt_window()` posiciona novas janelas em cascata (40 px de deslocamento,
  ciclo de 8 posicoes) em vez de empilhar todas em `(0, 0)`

### Fase 10: Foco ao passar o mouse e empilhamento

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- Seleciona `ENTER_WINDOW` nas janelas adotadas
- `EnterNotify` foca e traz a janela para o topo da pilha (`StackMode::ABOVE`)
- `ButtonPress` no fundo tambem traz a subjanela clicada para o topo

### Fase 11: Programas filhos sem `WAYLAND_DISPLAY` no backend X11

**Arquivo:** `mide/src/compositor/main.rs` (atualizado)

- Flag global `X11_BACKEND` definida na escolha do backend
- `child_env()` remove `WAYLAND_DISPLAY` nesse modo; os apps do mide-ui
  escolhem o caminho X11 automaticamente

### Fase 12: EWMH (`_NET_WM_STATE` e struts)

**Arquivo:** `mide/src/compositor/x11_backend.rs` (reescrito em torno de
um `Shared` com conexao, atomos, cena e estado de gerenciamento)

- Atomos EWMH internados; na raiz: `_NET_SUPPORTED`,
  `_NET_CLIENT_LIST`, `_NET_ACTIVE_WINDOW`, `_NET_WORKAREA` e
  `_NET_SUPPORTING_WM_CHECK` (janela auxiliar + `_NET_WM_NAME`)
- `_NET_WM_STATE` por `ClientMessage`: maximizar vertical/horizontal e
  tela cheia, com a geometria original guardada e restaurada
- Estado inicial `_NET_WM_STATE` lido na adocao da janela
- `_NET_CLOSE_WINDOW` envia `WM_DELETE_WINDOW` ao cliente
- `_NET_WM_STRUT`/`_NET_WM_STRUT_PARTIAL` de janelas de camada
  (override-redirect) recalculam a area util publicada em
  `_NET_WORKAREA`; maximizar usa essa area
- `ConfigureRequest` de janela maximizada/em tela cheia e ignorado

**Testes no Xvfb:** com uma barra de teste reservando 32 px embaixo,
`_NET_WORKAREA` virou `0,0 1024x736`; maximizar o `xterm` deu
`1024x736+0,0`; tela cheia deu `1024x768+0,0`; remover os estados
restaurou a geometria original.

---

## mide-ui: backend X11 minimo

**Arquivos:** `mide-ui/Cargo.toml`, `mide-ui/src/kit/mod.rs`,
`mide-ui/src/kit/app.rs`, `mide-ui/src/kit/x11.rs` (novo)

- `x11rb = "0.13"` adicionado
- `kit/x11.rs`: janela X11 comum, render tiny-skia -> `XPutImage`,
  teclado (mapa de keysyms do servidor) e ponteiro, fechar por
  `WM_DELETE_WINDOW`, titulo em `WM_NAME`/`_NET_WM_NAME`, `WM_CLASS`,
  `_NET_WM_PID` e loop `calloop` a ~25 FPS
- Redesenha apos cada evento de entrada para preservar a semantica do
  Wayland (pressao e soltura em quadros separados)
- `run()` escolhe X11 quando nao ha socket Wayland valido, ou com
  `MIDE_GUI_BACKEND=x11`
- `paint_window_background()` passou a ser `pub(super)`

**Nao coberto (por enquanto):** camadas do compositor (barra, dock,
overlay), arrasto de arquivos, teclado na tela e escalas fracionarias.

### Teste do mide-ui no Xvfb

- Exemplo `mide-ui-demo` abriu janela 900x560 com titulo e `WM_CLASS`
  corretos e renderizacao identica ao Wayland (captura conferida)
- Clique em "Controles" trocou a tela; digitacao em "Buscar" mostrou
  `teste` com anel de foco e botao de limpar
- Nenhum erro no log

---

## Como testar

```bash
cd /home/logan/Downloads/src/mide/mide
MIDE_BACKEND=x11 cargo run
```

Isso abre uma janela X11 com o mide renderizando um fundo com cor variando suavemente.

## Commits no branch port-x11 (mide/)

1. `eaa6814` — estado inicial: mide/mide-ui rodando em Wayland (repo pai)
2. `ab399e7` — Fase 1: backend X11 basico integrado
3. `b2effb0` — Fase 2: renderizacao X11 integrada
4. `4dbf829` — Fase 3: renderizacao X11 com XPutImage
5. `b4ad47a` — Fase 4: cena de renderizacao X11 integrada ao backend
6. `bcacb99` — Fase 5: suporte inicial a janelas X11 clientes
7. `11b07fa` — Fase 6: foco de entrada para janelas X11 clientes
8. `8aa0f95` — Fase 7: redimensionamento da saida X11
9. `f29ed6a` — Fase 8: XWayland desativado no backend X11
10. `cef601f` — Fase 9: posicionamento em cascata
11. `d4e9014` — Fase 10: foco ao passar o mouse e empilhamento
12. `92ace7f` — Fase 11: programas filhos sem WAYLAND_DISPLAY
13. `a804741` — Fase 12: EWMH (`_NET_WM_STATE` e struts)
14. `c8780c4` — Fase 13: atalhos globais (`XGrabKey`)
15. `e1e3382` — tela de bloqueio X11
16. `ce29302` — escala de saida fracionaria (MIDE_OUTPUT_SCALE)
17. `96480bf` — cena de renderizacao desenha janelas clientes

## Commits no branch port-x11 (mide-ui/)

1. `93be3b3` — backend X11 minimo do mide-ui
2. `ee5183c` — camadas X11 (override-redirect, strut, shape)
3. `8d89a25` — area de transferencia X11 (CLIPBOARD)
4. `7d605d7` — arrasto de arquivos X11 (Xdnd)

## O que ainda falta (proximos passos)

### Prioridade alta

Nenhuma pendente de alta prioridade.

### Prioridade media

| Tarefa | Status |
|--------|--------|
| Integrar cena de renderizacao | Concluido: `x11_scene.rs` desenha cada janela cliente com borda por estado EWMH via `X11Render::draw_scene` (software/XPutImage). Integracao direta com `crate::render::Scene` nao e viavel no X11 (depende de `GlesRenderer`/Wayland). |
| Tela de bloqueio | Concluido: janela override-redirect em tela cheia + foco nela; qualquer tecla desbloqueia (MVP). Atalho `super+l`/`ctrl+super+q`. |
| Escalas fracionarias | Concluido: `X11Scene::output_scale` via `MIDE_OUTPUT_SCALE` (sessao inteira; sem equivalente X11 a `wp_fractional_scale_v1`). |
| Arrasto de arquivos | Concluido: `XdndAware` anunciado, `XdndEnter/Position/Drop/Leave/Finished` tratados, `text/uri-list` entregue em `input().dropped`. |

## Concluidos (port X11)

Compositor (`mide`, branch `port-x11`):
1. Backend X11 basico integrado
2. Renderizacao X11 integrada
3. Renderizacao X11 com XPutImage
4. Cena de renderizacao X11 integrada ao backend
5. Suporte inicial a janelas X11 clientes
6. Foco de entrada para janelas X11 clientes
7. Redimensionamento da saida X11
8. XWayland desativado no backend X11
9. Posicionamento em cascata
10. Foco ao passar o mouse e empilhamento
11. Programas filhos sem WAYLAND_DISPLAY
12. EWMH (_NET_WM_STATE e struts)
13. Atalhos globais (XGrabKey)
14. Cena de renderizacao desenha janelas clientes
15. Tela de bloqueio X11
16. Escala de saida fracionaria (MIDE_OUTPUT_SCALE)
17. Decocoes do lado do servidor (barra de titulo, botoes fechar/maximizar, arrastre)
18. Desbloqueio via property X11 (_MIDE_UNLOCK) para app de bloqueio
19. Conteudo real de janelas clientes via XGetImage
20. Gerenciamento de janelas WM (Alt+Tab, minimizar/restaurar, show desktop)

mide-ui (branch `port-x11`):
1. Backend X11 minimo (janela, render, teclado, ponteiro)
2. Camadas X11 (override-redirect, strut, shape)
3. Area de transferencia X11 (CLIPBOARD)
4. Arrasto de arquivos X11 (Xdnd)
5. App de bloqueio de tela (mide-lock, exemplo)

**Nao coberto (por enquanto):** integracao direta com `crate::render::Scene` (GlesRenderer/Wayland), escala por output (sessao inteira apenas), desempenho de XGetImage em janelas grandes, teclado na tela.

## Em andamento

Nenhuma tarefa em andamento.

## Proximos passos possiveis

| Tarefa | Descricao | Desafio |
|--------|-----------|---------|
| Desempenho XGetImage | Redesenho apenas de areas danificadas em vez de recapturar tudo | Rastreamento de dano por janela |
| Tela de bloqueio com senha grafica | mide-lock integrado como app oficial do compositor | UX de senha e feedback visual |
| Escalas por output | MIDE_OUTPUT_SCALE por monitor em vez de sessao inteira | Gerenciamento de multiplas saidas X11 |
| Validacao em sessao real (:0) | Testar no display do usuario em vez de Xvfb | Risco de afetar a sessao atual |

---

### Fase 20: Gerenciamento de janelas WM (Alt+Tab, minimizar, show desktop)

**Arquivo:** `mide/src/compositor/x11_backend.rs` (atualizado)

- `LayoutState` ganhou o campo `minimized: Vec<xproto::Window>` para rastrear janelas minimizadas
- `switch_windows(forward)`: alterna para a proxima (Alt+Tab) ou anterior (Alt+Shift+Tab) janela mapeada, usando a ordem de adocao e o `active` como referencia
- `minimize_window(window)`: desmapeia a janela (`XUnmapWindow`) e adiciona à lista de minimizadas; limpa `active` se for a janela focada
- `restore_window(window)`: remove da lista de minimizadas, remapeia (`XMapWindow`) e foca a janela
- `show_desktop()`: minimiza todas as janelas mapeadas (equivalente a Super+D)
- `restore_all()`: restaura todas as janelas minimizadas (sair do show desktop)
- `toggle_maximize_window(action)`: alterna maximizar/restaurar da janela com foco, respeitando `Action::Maximize`, `Action::Unmaximize` e `Action::ToggleMaximize`
- O `handle_event` intercepta as ações de janela antes de chamar `run_action()` (que e Wayland-specifico), roteando `SwitchWindows`, `SwitchWindowsBack`, `Maximize`, `Unmaximize`, `ToggleMaximize`, `Minimize` e `ShowDesktop` para as funcoes X11 correspondentes

**Configuracao:** os atalhos ja existiam em `config.rs` (`alt+tab`, `alt+shift+tab`, `super+tab`, `super+shift+tab`, `super+up`, `super+down`, `alt+f10`, `super+h`, `super+d`); agora sao tratados no backend X11.

---

### Compilacao de todos os programas do mide

**Arquivo:** `mide/Cargo.toml` (atualizado)

Todos os 29 programas do DE foram adicionados como `[[bin]]` separados no Cargo.toml:

| Programa | Funcao |
|----------|--------|
| mide-desktop | Area de trabalho (icones) |
| mide-dock | Dock lateral |
| mide-bar | Barra superior |
| mide-notifications | Servidor de notificacoes |
| mide-keyboard | Teclado na tela |
| mide-portal | Portal desktop (FileChooser, etc.) |
| mide-polkit-agent | Agente de autenticacao polkit |
| mide-terminal | Terminal |
| mide-screenshot | Captura de tela |
| mide-search | Buscador (Spotlight-style) |
| mide-launcher | Launcher de aplicativos |
| mide-settings | Configuracoes do sistema |
| mide-files | Gerenciador de arquivos |
| mide-calculator | Calculadora |
| mide-code | Editor de codigo |
| mide-login | Tela de login (greetd) |
| mide-writer | Editor de texto |
| mide-player | Player de video |
| mide-install | Instalador do sistema |
| mide-new | Criador de apps mide-ui |
| mide-chooser | Seletor de arquivos para portais |
| mide-screencast-picker | Seletor de captura de tela |
| mide-screenshot-editor | Editor de capturas |
| mide-lock | Tela de bloqueio |
| mide-askpass | Janela de senha admin |
| mide-sudo | Sudo com interface grafica |
| mide-logs | Visualizador de logs |
| mide-ctl | Controle do compositor via socket |
| mide-about | Janela "Sobre este computador" |

O `spawn_client()` encontra os binários ao lado do executável do mide ou no `PATH`.

**Suporte a programas nativos no backend X11:**

| Programa | Status no X11 | Motivo |
|----------|--------------|--------|
| mide-terminal | Funciona | App X11 externo, adotado pelo WM |
| mide-screenshot | Funciona | App X11 externo |
| mide-search | Funciona | App X11 externo |
| mide-launcher | Funciona | App X11 externo |
| mide-settings | Funciona | App X11 externo |
| mide-files | Funciona | App X11 externo |
| mide-calculator | Funciona | App X11 externo |
| mide-code | Funciona | App X11 externo |
| mide-writer | Funciona | App X11 externo |
| mide-player | Funciona | App X11 externo |
| mide-install | Funciona | App X11 externo |
| mide-new | Funciona | App X11 externo |
| mide-chooser | Funciona | App X11 externo |
| mide-screencast-picker | Funciona | App X11 externo |
| mide-screenshot-editor | Funciona | App X11 externo |
| mide-lock | Funciona | App X11 externo |
| mide-askpass | Funciona | App X11 externo |
| mide-sudo | Funciona | App X11 externo |
| mide-logs | Funciona | App X11 externo |
| mide-ctl | Funciona | App X11 externo |
| mide-about | Funciona | App X11 externo |
| mide-desktop | Funciona | Janela de camada X11 pelo kit (testado no Xvfb: ícones da área de trabalho) |
| mide-dock | Funciona, parcial | Janelas X11 pela abstração: dock, dicas e menu da pilha testados no Xvfb; ampliação, pulo e ocultar não testados (ampliação está desligada na configuração de teste) |
| mide-bar | Funciona | Janela de camada X11 pela abstração `shell::surface`: barra, menus (com clique fora), dicas (testado no Xvfb) |
| mide-notifications | Funciona | Janela de camada X11 (override-redirect), mesmo visual (testado no Xvfb) |
| mide-keyboard | Funciona, em teste | Usa input-method-v2 no Wayland; no X11 é um app do kit numa faixa embaixo, digitando por XTEST (`Session::type_keysym`). Sempre aberto (sem saber de campo de texto) |
| mide-polkit-agent | Pulado | Cliente Wayland |
| mide-portal | Funciona, só no mide | Só D-Bus; fora da sessão do mide não sobe (como antes, para não tirar o portal do outro desktop) |
| mide-login | Não se aplica | Greeter do greetd: só existe na sessão DRM, não num X11 |

**O que falta para cobertura completa:**
1. Testes com o usuário na sessão real (Wayland não foi exercitado nesta etapa; só compilou).
2. Dock no X11: ocultar inteligente validado (com xterm cobrindo a dock, a dock desce; ao fechar, volta). Ampliação e pulo validados no Xvfb. A faixa de revelação (`peek`) validada: com a dock escondida, o ponteiro na borda de baixo a traz de volta.
3. Teclado no X11: Shift e acentos validados (segurar a letra abre as variações; soltar sobre uma digita o acento, com tecla remapeada quando o layout não tem o caractere). Faixa de atalhos Ctrl (desfazer, refazer, recortar, copiar, colar) validada: envia Ctrl+letra pelo XTEST. Modo flutuante no X11 validado: `mide-keyboard --float` abre o teclado pequeno no canto inferior direito (camada de canto, sem tirar o foco). Escolhido ao iniciar: trocar ao vivo exigiria reabrir a janela.
4. Fundo: no X11 as barras compõem sobre a cor do tema (sem o vidro do compositor). Em andamento (sem commit): camadas com visual ARGB de 32 bits, quando o servidor tem um (criação confirmada: a barra sai com profundidade 32). Opt-in (`MIDE_X11_ARGB=1`). O print do usuário (`Captura_de_tela_20261110_104638.png`) **não** valida isso: a sessão usava o backend winit/Wayland (log: `backend: winit`), que não passa pelas camadas X11. Falta testar com o backend X11 do mide sob um compositor (KWin ou picom). Neste ambiente de teste o KWin não compõe (sem `_NET_WM_CM_S0`), então a transparência não pôde ser confirmada aqui. Confirmado: a janela da dock sai em profundidade 32 com MIDE_X11_ARGB=1. Achado: com vidro líquido, a dock pinta o fundo com `glass`, que no X11 sai preto e opaco nos cantos; a correção (usar o preenchimento translúcido no X11) está no código, sem commit até validar.

Corrigido nesta rodada: o cliente de controle (`mide-ui`) montava o socket só com `WAYLAND_DISPLAY`, que o X11 não passa aos filhos; agora usa `MIDE_SOCKET` (e os filhos X11 recebem essa variável). Isso fazia o `mide-ctl` falhar e a dock nunca saber de janela por cima.

Ficou pronto nesta etapa: `mide-notifications` no X11 (mesmo núcleo de banners, janela X11 em vez de camada Wayland) e o `mide-desktop` (já usava o kit). O `mide-portal` roda no X11 (só D-Bus) e fica desligado fora da sessão do mide por decisão. O `mide-login` não se aplica.

Apps X11 externos (xterm, firefox, etc.) funcionam normalmente: são adotados pelo WM X11 com posicionamento em cascata, Alt+Tab, minimizar, show desktop, etc.

---

## Arquivos criados no branch port-x11

- `mide/src/compositor/x11_backend.rs` — backend X11 completo (conexao, janela, eventos, renderizacao)
- `mide/src/compositor/x11_render.rs` — renderizacao X11 via XPutImage
- `mide/src/compositor/x11_scene.rs` — cena X11 (janelas clientes, saida)
- `mide-ui/src/kit/x11.rs` — cliente X11 minimo do mide-ui

## Arquivos modificados no branch port-x11

- `mide/src/compositor/main.rs` — modulos x11, suporte a MIDE_BACKEND=x11 e ambiente dos filhos
- `mide-ui/src/kit/app.rs` — `run()` escolhe X11 quando nao ha Wayland
- `mide-ui/src/kit/mod.rs` — registra o modulo x11
- `mide-ui/Cargo.toml` — dependencia x11rb
- `mide/Cargo.toml` — dependencias glow e raw-window-handle

## Relatorios relacionados

- `ANALISE.md` — analise completa de viabilidade do port
- `RECOMMEND.md` — veredito e recomendacao (resumo de ANALISE.md)

---

Ultima atualizacao: fases 1-20 no compositor (incluindo WM: Alt+Tab, minimizar, show
desktop), DISPLAY e MIDE_BACKEND definidos para filhos, filtros de clientes
Wayland-exclusivos, todos os 29 programas do mide compilados como bins separados,
e 1-5 no mide-ui concluidos e testados no Xvfb: conexao, janelas clientes,
EWMH/struts, camadas, clipboard, atalhos globais, cena de renderizacao, tela de
bloqueio, escala de saida, decocoes do servidor, desbloqueio via property e
conteudo real de janelas via XGetImage.
## Port X11: kit recriado e teste da dock (2026-11-10)

- `mide-ui` (port-x11): `kit::x11_layer` (camadas, borda reservada, forma, XTEST), laço X11 do kit (`kit::run` sem Wayland), `MIDE_SOCKET` no controle e recusa de área de trabalho e tela de bloqueio no X11. Commits `5383fa4`, `62dc913`, `5789c81`.
- Teclado na tela no X11 validado no `:65`: acentos, Ctrl+c e desenho da faixa.
- Dock no X11 validada no `:65`: coberta com uma janela, desce de 703 para 773; livre, volta a 703 e `dock_covered` acompanha.
- O `no` do teste anterior era do teste: o compositor reposiciona a janela adotada em cascata (80,80), então ela não cobria a dock. O teste precisa mover a janela depois de adotada.
- Pendente: transparência real (`MIDE_X11_ARGB=1`) com compositor de verdade; menus, dicas e notificações da barra no X11; causa da tela branca no `:0`.

## Atualização: X11 com janelas gerenciadas e cliques (2026-11-12)

- Kit (`mide-ui`, `port-x11`): janelas de conteúdo inteiro gerenciadas, com foco de teclado e luzes que pedem ações ao gerenciador; cantos pelo recorte; fundo do tema sem ARGB. Publicado no fork até `4dc451e`.
- Compositor (`mide`, `port-x11`): recorte da área de trabalho, BGRX, desenho sob demanda, dica Motif, minimizar e arrasto por mensagem, sem grab de botão sobre os apps.
- Dock: cantos, faixa de revelação, dica e ampliação sem faixa preta.
- Pacote Slackware: `mide-x11-0.10.72-x86_64-N.txz`, número de build sobe a cada pacote. Sessão `mide_x11` para o SDDM.
- Pendente: arrasto sob o KWin; restaurar minimizadas; foco ao clicar; cantos das barras e menus; teste real no notebook.

## Atualização: barra superior, barra de título X11 e minimizar (2026-11-16)

Commits no `mide` (branch `port-x11`, enviados ao `origin`):
- `03f56f6`: a barra superior no X11 não mede o tom do fundo (o compositor X11 não faz isso). O texto agora segue o tema: escuro no tema claro, claro no escuro. Antes ficava branco sobre fundo claro. Também entram ajustes pendentes do compositor X11 e de tela cheia de sessões anteriores.
- `59d662c`: cada janela X decorada (xterm, xclock e outros apps X) ganha uma janela própria para a barra de título, filha da janela de composição e mantida logo acima do cliente (posição, mapeamento e pilha). Antes a barra ficava no canvas de fundo e era coberta por qualquer janela que passasse por cima. Cliques na barra são entregues ao cliente. Também entra o botão de minimizar, amarelo, à esquerda do maximizar, que chama o minimizar já existente.

Verificação:
- Compilação sem erros novos, e testes do compositor (`cargo test --bin mide`): 100 de 100 passaram. Foram rodados antes do botão de minimizar.
- Testes da barra superior (`cargo test --bin mide-bar`): 4 de 4 passaram.
- Sessão de teste no Xephyr `:66`: contraste da barra conferido em print; barras do xterm e do xclock aparecem por cima das Configurações; clique em minimizar esconde o xclock.
- Você testou maximizar e restaurar, e funcionam.

Não verificado:
- Restaurar uma janela minimizada pelo Alt+Tab: o XFCE do ambiente de teste captura a tecla. O controle de teste (`sessao.ctl`) não restaura janelas X11 minimizadas.
- A sessão de teste caiu duas vezes com o servidor X encerrando a conexão. O log do compositor não tem panic; a causa não foi identificada.

Limitações da barra de título:
- Só a barra de título foi movida para janela própria. As bordas laterais e a inferior continuam no canvas e ainda podem ser cobertas por outras janelas.

Pendências do port X11:
- Restaurar minimizadas e alternar com Alt+Tab (depende de decidir o caminho de teste com o XFCE).
- Arrasto sob o KWin, foco ao clicar, cantos das barras e menus.
- Transparência real (`MIDE_X11_ARGB=1`) com compositor de verdade.
- Menus, dicas e notificações da barra no X11 (parte já feita em commits anteriores).
- Bordas laterais e inferior das janelas X11 para a janela própria, se o problema voltar a aparecer.
- Teste no notebook real.

## Execução autônoma: restauração, bordas, foco e arrasto no X11 (2026-11-16)

Base: `59d662c`. Commits no `mide` (branch `port-x11`):
- `d929714` tests/x11: minimizar e restaurar (WM_CHANGE_STATE, controle `focus <id>`, Alt+Tab). 10/10. O caminho já existia (a8d8fcf, c165861); o teste comprova.
- `4ee92ff` bordas esquerda, direita e inferior em janelas próprias acima do cliente, na mesma cadeia da barra de título (sync_bars). Antes as bordas ficavam no fundo e eram escondidas pelo cliente. Teste `tests/x11/bordas-sobreposicao.sh`: 4/4.
- `63aa0da` foco ao clicar. Bug: o clique no conteúdo de um app X chega pela janela do cliente (ou por uma subjanela interna, como a do xclock), com coordenadas relativas a ela; o código focava a subjanela (não é cliente) e não mudava o foco. Agora o alvo é a janela de cliente de cima sob o ponteiro (`topmost_client_at`, pelas coordenadas absolutas do clique). Teste `tests/x11/foco-clique.sh`: 4/4.
- `5f27e61` teste de arrasto pela barra de título: `tests/x11/arrasto-titulo.sh`, 2/2. Sem mudança no compositor.

Verificação:
- `cargo test --bin mide`: 100/100 (depois de cada mudança de código).
- Suíte `cargo test --workspace` (linha de base): 390 passaram e 1 falhou: `code::lsp::tests::conversa_com_servidor`, do editor de código, não do X11. Rodado sozinho, passa. Falha intermitente sob carga; não investigado a fundo.
- Testes X11 em Xvfb isolado: minimizar-restaurar 10/10, bordas 4/4, foco 4/4, arrasto 2/2.

Decisões e limites:
- Alt+Tab no XFCE: o ambiente de teste da sessão real captura a tecla. Nos testes, o Alt+Tab do mide funciona (Xvfb não tem XFCE). O problema é do ambiente, não do mide; não há correção no compositor.
- Arrasto sob KWin, cantos das barras e menus/notificações no X11: não testados (não há KWin no Xvfb). Ficam pendentes.
- Transparência real (`MIDE_X11_ARGB=1`): o kit `mide-ui` só usa o visual com alfa se alguém tiver `_NET_WM_CM_S0`. O compositor `mide` não reivindica essa seleção, e a cena copia os pixels dos clientes sem misturar alfa; reivindicá-la agora deixaria as cores erradas. Decisão: manter desligado na sessão. Pendente um compositor que misture alfa de verdade.
- Clippy do workspace (`cargo clippy --workspace`): termina sem erro, com 319 avisos. A maioria já existia (if colapsável, tipos complexos, campos atribuídos depois do Default); não foram corrigidos todos. Os avisos das linhas novas do X11 foram limpos no commit `7650c3a`.
- Commit `7650c3a`: limpeza dos avisos do sync das peças da decoração (sem mudança de comportamento).

Estado ao fim desta execução: 6 commits no `mide` (`d929714` a `7650c3a`), tudo enviado ao `origin` só até `59d662c` (o restante ainda não foi enviado).

## Fase 5: transparência (`MIDE_X11_ARGB`) (2026-11-17)

Verificação com o teste que já existia no `mide-ui` (`tests/x11/argb.sh`) e checagem direta do stderr em Xvfb isolado:
- Sem compositor, flag desligada: janela em 24 bits, sem erro.
- Sem compositor, `MIDE_X11_ARGB=1`: aviso "ignorado, sem compositor (`_NET_WM_CM_S0`)" e 24 bits. Sem `BadMatch`.
- Com compositor externo (`xcompmgr`): janela em 32 bits, metade semitransparente com 50% de mistura sobre o fundo.
- `tests/x11/conformidade.sh` do `mide-ui`: 20/20.

Decisão: o compositor `mide` não reivindica `_NET_WM_CM_S0`, então dentro da sessão do mide o caminho com alfa fica desligado. Ligar exige um compositor X11 que misture o alfa dos clientes (a cena atual copia os pixels sem mistura).

Não feito: teste do `mide` com alfa real (depende da decisão acima). Não houve mudança de código nesta fase.

## Fase 6: validação final (2026-11-17)

Resultado desta rodada:
- `cargo test --workspace --no-fail-fast`: todos os binários passaram (391 no maior bloco, 6 ignorados), sem falhas. Inclui o teste do LSP que falhou na linha de base e passou desta vez (intermitente sob carga).
- Testes X11 em Xvfb isolado: minimizar-restaurar 10/10, bordas 4/4, foco ao clicar 4/4, arrasto pela barra 2/2; kit `mide-ui`: conformidade 20/20, ARGB sem BadMatch nos dois modos.

Checklist para validar no notebook real (sessão `mide_x11`):
1. Barra superior legível nos temas claro e escuro, com papel de parede claro e escuro.
2. Janelas de app X (xterm, xclock, apps GTK/Qt sob XWayland ou X nativo): barra de título e bordas por cima das janelas que passam por baixo.
3. Botões da barra: minimizar (amarelo), maximizar e fechar funcionam.
4. Minimizar, depois restaurar pelo Alt+Tab do mide (no notebook, sem XFCE capturando a tecla) e pela dock.
5. Clicar no conteúdo de uma janela não focada a traz para a frente e dá o foco.
6. Arrastar pela barra de título, incluindo sob o KWin, se estiver na mesma sessão.
7. Cantos das janelas e das barras; menus da barra superior; dicas ao passar o mouse; notificações: pendentes, ver se aparecem por cima.
8. Desempenho: uso de CPU do compositor com 3 a 4 janelas X abertas no Core 2 Duo (ideal: sem picos constantes); logs em `~/.local/state/mide/logs/mide.log`.
9. Não rodar `MIDE_X11_ARGB=1` esperando transparência: a sessão do mide não ativa o alfa (ver Fase 5).

Pendências ao fim desta fase:
- Clippy: avisos antigos do workspace ainda existem (a maioria já estava lá); só os do código novo do X11 foram limpos.
- Arrasto sob KWin, cantos, menus, dicas e notificações no X11: não testados em ambiente real.
- Transparência real: depende de um compositor X11 que misture o alfa.

## Fase 7 (PoC): XComposite + EGL, parada no checkpoint 1 (2026-11-17)

Crate isolado `mide/poc/poc_xcomposite` (fora do workspace do mide, sem mudar o compositor nem o kit). Pipeline: janela-fonte ARGB redirecionada, `XCompositeNameWindowPixmap`, `eglCreateImageKHR(EGL_NATIVE_PIXMAP_KHR)` + `glEGLImageTargetTexture2DOES`, quad em pipeline fixa (`glBegin`/`glTexCoord2f`/`glVertex2f`, sem shaders, sem VAO/FBO), blend pré-multiplicado, leitura do framebuffer para conferir a transparência. Sem `XGetImage`.

Resultado:
- NVIDIA GT 1030 no `:0` (`__EGL_VENDOR_LIBRARY_FILENAMES=.../10_nvidia.json`), EGL pelo platform Xlib: PASS. Metade semitransparente sai `80 40 20 80`, metade opaca `00 00 ff ff`, e a fonte que muda para verde aparece no destino. O driver entrega GL 4.6 de compatibilidade (o `MESA_GL_VERSION_OVERRIDE` só vale no Mesa), então este teste não prova o perfil 2.1 por si só.
- Mesa com `MESA_GL_VERSION_OVERRIDE=2.1` (llvmpipe, Xvfb e `:0`): o contexto sobe em GL 2.1, mas `eglCreateImageKHR(EGL_NATIVE_PIXMAP_KHR)` falha (`0x300c`). A causa provável é a falta de DRI3 (o Mesa avisa "failed to create dri2 screen" e cai em llvmpipe), mas não confirmei a causa exata. Sem a importação, não há caminho dentro do GL 2.1 sem cópia pela CPU.
- Redireção Manual é recusada no `:0` (`BadAccess`), porque o `xfwm4` já é o compositor da sessão. A PoC cai para Automatic só para o teste. Quando o mide for o compositor, esse conflito não existe.

Bloqueio para o checkpoint 1: o critério "rodar com OpenGL 2.1 e mostrar transparência" não fecha em Mesa sem DRI3. Decisão pendente: (a) fallback por upload na CPU do conteúdo do pixmap (XShmGetImage + `glTexImage2D`) só para máquinas sem DRI3, com o caminho EGL como principal; (b) testar GLX_EXT_texture_from_pixmap como alternativa; (c) exigir DRI3 e recusar sessões sem ele.

Não feito: integração no compositor (fase 2), transparência real vista na tela com um compositor X11, `cargo test --bin mide` (o código do mide não mudou nesta fase).

## Fase 7 (PoC): nova rodada de testes (2026-11-17)

Build: `cargo build -j 2 --release` com `nice -n 19` em `mide/poc/poc_xcomposite` (crate isolado, fora do workspace do mide).

- **NVIDIA GT 1030 (`:0`, EGL pelo platform Xlib, GL 4.6 NVIDIA 580.178.04):** PASS (`RESULTADO: PASS`, 40 quadros). Checagens: semi-transparente `80 40 20 80`, opaca `00 00 ff ff`, conteúdo vivo `00 ff 00 ff`. A redireção Manual foi recusada (`BadAccess`, o xfwm4 é o compositor da sessão), então a PoC usou Automatic só para o teste.
- **llvmpipe (Xvfb `:99` isolado, `LIBGL_ALWAYS_SOFTWARE=1 MESA_GL_VERSION_OVERRIDE=2.1`):** o contexto subiu em GL 2.1 (`2.1 Mesa 26.2.7`), a checagem de versão passou e a PoC recusou por renderização por software (`RECUSADO`, código de saída 2), antes da importação EGL. Ou seja, a importação do pixmap em llvmpipe não foi exercitada nesta rodada; o resultado anterior (`eglCreateImageKHR` → `0x300c`) continua valendo.
- **Limitação:** a NVIDIA reporta GL 4.6, então o perfil 2.1 não foi provado por ela. O teste de 2.1 só existe em Mesa, e lá a importação do pixmap falha sem DRI3.
- **Código:** a checagem `gl_version` (piso 2.1) está em `poc/poc_xcomposite/src/main.rs`, commitada junto com esta nota.

Decisão do checkpoint 1: opção (c), recusar sem GL de hardware e sem fallback por CPU (commit `e994f9e`, "opção 3"). As opções (a) upload na CPU (XShmGetImage + `glTexImage2D`) e (b) GLX_EXT_texture_from_pixmap continuam como alternativas, não implementadas.

## Fase 7 (PoC, opção b): GLX_EXT_texture_from_pixmap (2026-11-17)

Experimento do fallback sem DRI3 (`mide/poc/poc_xcomposite/src/glx_tfp.rs`, módulo chamado pelo `poc_xcomposite` quando o servidor não tem DRI3, ou com `--glx`; a política de recusa do caminho EGL não mudou). Pipeline: pixmap de conteúdo → `glXCreatePixmap` (fbconfig de 32 bits) → `glXBindTexImageEXT` a cada quadro → quad GL 2.1 → `glXReleaseTexImageEXT`. Não recusa renderização por software, para medir o caminho.

- **llvmpipe (Xvfb, GL 2.1 Mesa 26.2.7):** FAIL só na transparência. A cor é certa e o conteúdo vivo funciona (verde aparece), mas o alfa vira 1 (`80 40 20 ff` em vez de `80 40 20 80`). O servidor guarda o alfa certo (pixel de origem `B,G,R,A = 20 40 80 80`), então o Mesa perde o alfa no tfp. Sem o bind a cada quadro, o conteúdo não atualizava: o Mesa copia no bind.
- **NVIDIA (`:1`, GL 4.6):** não rodou. `NameWindowPixmap` falha com `BadMatch`. O binário EGL `poc_xcomposite` falha da mesma forma no `:1`, que passou no `:0` antes; é o ambiente da sessão atual, não o código GLX. Para testar, é preciso um display onde a janela de origem fique visível e redirecionada.
- **Não verificado:** a orientação vertical (Y invertido: o fbconfig reporta `true`; o teste de cor não distingue cima de baixo, pois as metades são uniformes na vertical).

Conclusão parcial: o caminho GLX funciona para cor e conteúdo vivo no llvmpipe, mas perde o alfa no Mesa. Para a transparência, precisa-se de outro driver ou de outro caminho; a decisão de produto continua a da opção 3.

### Ajustes desta rodada (2026-11-17)

- Escolha de caminho em `main.rs`: DRI3 presente → EGL; ausente ou `--glx` → GLX.
- Checagem da extensão: `glXQueryExtensionsString` (servidor) **não** traz `GLX_EXT_texture_from_pixmap` no NVIDIA, nem depois do contexto; `glXGetClientString` traz. Aceita-se a extensão se qualquer uma das duas strings a trouxer. Recusa com mensagem clara se nenhuma trouxer.
- Atributos: `glXBindTexImageEXT` recebe `NULL` (a especificação não define atributos para o bind; eles ficam no `glXCreatePixmap`). O pixmap é o de `XCompositeNameWindowPixmap`, não um `XCreatePixmap` vazio (que não recebe o conteúdo da janela). Acrescentado `GLX_WINDOW_BIT` ao fbconfig, para a janela GLX.
- Diagnósticos de leitura (não são caminho de desenho): `map_state` da janela de origem e o pixel de origem lido com `XGetImage` só para investigação; não viram fallback.
- llvmpipe (`MESA_GL_VERSION_OVERRIDE=2.1`, sem DRI3): caminho GLX escolhido; FAIL só no alfa (`80 40 20 ff` em vez de `80 40 20 80`). O servidor guarda o alfa certo, então o Mesa perde o alfa no tfp.
- NVIDIA (`:1`, `--glx`): `GLX_EXT_texture_from_pixmap` reconhecido pelo cliente; `NameWindowPixmap` falha com `BadMatch`, mesmo erro do caminho EGL nesse display. Ambiente, não GLX. Não rodou.

Checkpoint: o caminho GLX não entrega transparência no llvmpipe. Parado para revisão antes de qualquer decisão de produto.
