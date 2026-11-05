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

## O que ainda falta (proximos passos)

### Prioridade alta

| Tarefa | Descricao | Desafio |
|--------|-----------|---------|
| Integrar cena de renderizacao | Substituir o quadro de cor solida por `crate::render::Scene` | `Scene` depende de `GlesRenderer` do Smithay (Wayland-specific) |
| Janelas X11 clientes | Suportar reparenting, `_NET_WM_STATE`, foco via `XSetInputFocus` | Protocolo X11 completamente diferente do Wayland |
| Input X11 | Adaptar `input.rs` para eventos X11 (teclado, pointer, touch) | Usar eventos X11 em vez de Smithay `Seat` |

### Prioridade media

| Tarefa | Descricao | Desafio |
|--------|-----------|---------|
| mide-ui cliente X11 | Adaptar `mide-ui` para usar toolkit de cliente X11 | Substituir `smithay-client-toolkit` |
| Protocolos Wayland | Substituir xdg-shell, wlr-layer-shell, seat, output, shm, etc. | Nao ha equivalente direto no X11 para muitos protocolos |
| Tela de bloqueio | `ext-session-lock-v1` nao tem equivalente no X11 | Mecanismo alternativo necessario |
| Area de transferencia | `wl_data_device` precisa de substituto X11 | `XSelection` ou similar |

## Arquivos criados no branch port-x11

- `mide/src/compositor/x11_backend.rs` — backend X11 completo (conexao, janela, eventos, renderizacao)
- `mide/src/compositor/x11_render.rs` — renderizacao X11 via XPutImage

## Arquivos modificados no branch port-x11

- `mide/src/compositor/main.rs` — modulo x11_backend/x11_render, suporte a MIDE_BACKEND=x11
- `mide/Cargo.toml` — dependencias glow e raw-window-handle

## Relatorios relacionados

- `ANALISE.md` — analise completa de viabilidade do port
- `RECOMMEND.md` — veredito e recomendacao (resumo de ANALISE.md)

---

Ultima atualizacao: Fase 3 concluida. O backend X11 abre uma janela e renderiza frames continuamente.