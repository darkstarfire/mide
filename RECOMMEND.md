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