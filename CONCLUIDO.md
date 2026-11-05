# Port X11 do `mide` + `mide-ui` — Relatório de Conclusão

Tudo abaixo foi desenvolvido nas branches `port-x11` (repositórios `mide` e
`mide-ui`), testado exclusivamente em `Xvfb :99` (isolado, nunca na sessão `:0`
do usuário), e documentado no `ANDAMENTO.md` do repositório pai.

---

## O que foi feito e está funcional

### Compositor `mide` (backend X11)

| Item | O que entrega | Status |
|------|---------------|--------|
| Backend X11 básico | Conexão `x11rb`, janela de composição, loop `calloop`, render a 60 FPS via `XPutImage` | ✅ |
| Janelas clientes X11 | `MapRequest` → reparent sob a janela do mide; `ConfigureRequest`/`UnmapNotify`/`DestroyNotify` tratados | ✅ |
| Foco | `XSetInputFocus` ao adotar; foco segue o ponteiro (`EnterNotify`); clique traz janela para o topo (`StackMode::ABOVE`) | ✅ |
| Posicionamento | Cascata automática (+40 px, ciclo de 8 posições) | ✅ |
| Redimensionamento | `ConfigureNotify` atualiza saída e render | ✅ |
| EWMH / WM states | `_NET_SUPPORTED`, `_NET_CLIENT_LIST`, `_NET_ACTIVE_WINDOW`, `_NET_WORKAREA`, `_NET_SUPPORTING_WM_CHECK`, `_NET_CLOSE_WINDOW`; `_NET_WM_STATE` (maximizar vert/horz, tela cheia) com geometria original guardada/restaurada; `_NET_WM_STRUT`/`_NET_WM_STRUT_PARTIAL` recalculam a área útil | ✅ |
| Atalhos globais | `XGrabKey` na raiz para cada binding de `config.toml` (ex.: `super+a` → launcher, `super+l` → bloqueio) | ✅ |
| Tela de bloqueio | Janela `override-redirect` em tela cheia + foco nela; qualquer tecla desbloqueia (MVP) | ✅ |
| Escala de saída | `MIDE_OUTPUT_SCALE` (padrão 1,0; sessão inteira; sem equivalente X11 a `wp_fractional_scale_v1`) | ✅ |
| Cena de renderização | Desenha fundo + cada janela como retângulo com borda colorida pelo estado EWMH (software, sem OpenGL) | ✅ |
| XWayland | Não inicia no backend X11 (apps X11 usam o próprio servidor X) | ✅ |
| Ambiente dos filhos | `child_env` remove `WAYLAND_DISPLAY` no modo X11 para apps do `mide-ui` escolherem o caminho X11 | ✅ |
| Decorações do servidor | Barra de título, botões fechar (X) e maximizar, borda colorida por estado EWMH, arraste de janela pela barra de título | ✅ |
| Desbloqueio via property | Átomo `_MIDE_UNLOCK` na raiz; app de bloqueio define a property para solicitar desbloqueio | ✅ |
| Conteúdo real das janelas | Captura via `XGetImage` e composição dentro da decoração do servidor | ✅ |

### Framework `mide-ui` (cliente X11)

| Item | O que entrega | Status |
|------|---------------|--------|
| Backend X11 mínimo | Janela X11 via `x11rb`; render tiny-skia → `XPutImage`; teclado (mapa de keysyms) e ponteiro; `WM_DELETE_WINDOW`; título/`WM_CLASS`/`_NET_WM_PID`; loop `calloop` ~25 FPS | ✅ |
| Seleção de caminho | `run()` escolhe X11 automaticamente quando não há socket Wayland válido (ou `MIDE_GUI_BACKEND=x11`) | ✅ |
| Camadas | `Window::exclusive_zone(Edge, tamanho)` → `_NET_WM_STRUT_PARTIAL`; janelas de camada são `override-redirect` (barra/dock/overlay/canto); tipo EWMH (`DOCK`/`DESKTOP`/`NOTIFICATION`); forma de entrada via SHAPE (`Ui::input_area`) | ✅ |
| Área de transferência | `CLIPBOARD`: `XSetSelectionOwner`, `SelectionRequest` (`TARGETS`/`UTF8_STRING`/`STRING`/`TEXT`), `SelectionNotify`, `SelectionClear` | ✅ |
| Arrasto de arquivos | `Xdnd`: anuncia `XdndAware` (v5); trata `XdndEnter/Position/Drop/Leave/Finished`; `text/uri-list` entregue em `input().dropped` | ✅ |
| App de bloqueio | `mide-lock`: janela overlay com campo de senha; define `_MIDE_UNLOCK` na raiz quando correto | ✅ |

### Testes validados no Xvfb `:99`
- `xterm` adotado e reparentado dentro do compositor.
- `mide-ui-demo` renderiza idêntico ao Wayland dentro da janela do compositor.
- Clique, digitação em campo de busca, copiar/colar entre duas janelas `mide-ui`.
- Maximizar/tela cheia respeitando strut de barra de teste.
- Atalho global `super+a` disparando ação no compositor.
- Bloqueio/desbloqueio via `super+l`.
- `MIDE_OUTPUT_SCALE=2` dobrando janelas.
- Botão fechar (X) funciona; clique no botão fecha o xterm.
- Conteúdo do xterm visível dentro da decoração do servidor (captura XGetImage).
- Desbloqueio via `xprop -root -set _MIDE_UNLOCK 1`.

---

## O que falta / limitações conhecidas

| Item | Por que falta / impacto |
|------|------------------------|
| **Integração com `crate::render::Scene` do Smithay** | `Scene` depende de `GlesRenderer` (OpenGL ES), `smithay::output::Output`, `wl_surface`, etc. Não é viável no X11 sem reescrever grande parte do Smithay. A cena X11 de software (`x11_scene.rs` + `x11_render.rs`) é o substituto atual. |
| **Desempenho de XGetImage** | Recaptura todo o conteúdo de cada janela a cada quadro (~60 FPS). Para janelas grandes isso pode ser pesado. Faltaria rastreamento de dano parcial. |
| **Escala por output** | Atualmente é por sessão inteira (`MIDE_OUTPUT_SCALE`), não por monitor. |
| **Teclado na tela (on-screen keyboard)** | Não implementado. |
| **Binários do DE (barra/dock/desktop)** | `mide-desktop`, `mide-dock`, `mide-bar`, etc. precisam ser compilados para aparecer no menu de inicialização do compositor. |
| **Sessão real (`:0`)** | Testado apenas em `Xvfb :99`; não validado na sessão X do usuário. |

---

## Estado dos branches

- `mide` (port-x11): 19 itens entregues, último commit `855aecd` (XGetImage) — árvore limpa.
- `mide-ui` (port-x11): 5 itens entregues, último commit `ee91751` (app de bloqueio) — árvore limpa.
- Repositório pai (port-x11): `ANDAMENTO.md` atualizado e gitlinks — árvore limpa.

---

## Como testar

```bash
cd /home/logan/Downloads/src/mide/mide
MIDE_BACKEND=x11 cargo run           # compositor X11
# noutro terminal:
MIDE_BACKEND=x11 cargo run --bin mide-ui-demo   # ou qualquer app mide-ui
```

Ou diretamente no Xvfb:
```bash
Xvfb :99 -screen 0 1024x768x24 &
DISPLAY=:99 MIDE_BACKEND=x11 ./target/debug/mide
```

---

**Conclusão:** o port X11 cobre o conjunto funcional mínimo para usar o `mide` como servidor de exibição X11 e rodar apps `mide-ui` nele (janela, foco, EWMH, camadas, clipboard, arrasto, atalhos, bloqueio, escala, decorações, conteúdo real). O principal gap arquitetônico restante é a renderização composta com a cena Smithay/OpenGL, que exigiria um trabalho muito maior fora do escopo deste port.
