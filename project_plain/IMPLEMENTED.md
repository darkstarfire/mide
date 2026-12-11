# O que já foi implementado

## Etapa 1: esqueleto do projeto Rust

- Criado o projeto Cargo `mide` na raiz do repositório, como aplicação binária (edição 2024).
- Adicionado `.gitignore` ignorando a pasta `target/`.
- Instalado o Rust pelo rustup (versão 1.99.1 estável), porque não havia cargo na máquina.
- Verificado: `cargo build` e `cargo run` funcionam.

## Etapa 2: compositor Wayland mínimo (aceita clientes)

- Adicionado o Smithay 0.7.0 com as features de Wayland, desktop, renderização GL, winit, DRM, libinput, libseat e udev. Ainda não são usadas todas, mas já ficam prontas para as próximas etapas.
- Adicionados `tracing` e `tracing-subscriber` para os logs.
- Verificado que as bibliotecas de sistema da seção 10 do `RECURSES.md` estão instaladas (wayland, xkbcommon, libinput, libseat, libudev, gbm, libdrm, EGL, GLES, dbus, pipewire, pixman e fontconfig).
- `src/compositor/main.rs`: cria o display Wayland, abre o socket `mide-0` e roda o event loop (calloop). A cada 16 ms envia os eventos pendentes aos clientes.
- `src/compositor/state.rs`: estado global do compositor e os handlers dos protocolos mínimos: `wl_compositor`, `xdg_wm_base` (janelas e popups), `wl_shm`, `wl_seat` e `wl_data_device`.
- Teste feito: um cliente Wayland cru conectou em `mide-0`, recebeu a lista de globais e desconectou. Os logs confirmaram a conexão e a desconexão.
- Ainda não há renderização nem entrada de teclado ou mouse. Uma janela de cliente pode ser criada, mas não aparece na tela.

## Etapa 3: renderização no backend winit

- `src/compositor/backend_winit.rs`: cria uma janela winit (1280x800) dentro da sessão atual, registra a saída `mide-winit` (`wl_output`) e desenha a cada frame com `render_output` e `OutputDamageTracker`. Envia os frame callbacks aos clientes e entrega o `submit` ao backend.
- `src/compositor/state.rs`: agora há um `Space<Window>`. Cada toplevel novo entra mapeado em cascata (48 px + 32 px por janela). O commit atualiza a janela, e fechar a janela remove ela do espaço.
- Implementado `OutputHandler` e `delegate_output!`, necessários para o `wl_output`.
- Teste feito: o compositor abriu a janela winit sem erros nem panics. Um app GTK real (`gnome-calculator`) conectou em `mide-0`, criou uma janela (log `nova janela criada`) e fechou (log `janela fechada`).
- Limitação: a conferência visual do conteúdo da janela não foi feita por mim, porque não tenho acesso à tela. Os logs confirmam o fluxo, mas não a aparência final.

## Etapas A3, A4 e A5: teclado, ponteiro e foco por clique

- `src/compositor/input.rs`: recebe os eventos do winit e os repassa ao seat. Teclado com keymap padrão (xkbcommon). Ponteiro com movimento, botões e rolagem, enviados à superfície sob o cursor.
- Clique com o botão esquerdo traz a janela para frente, dá a ela o foco do teclado e marca só ela como ativa (configure com o estado `Activated`).
- `src/compositor/state.rs`: `State::new` agora retorna `Result`, porque criar o teclado pode falhar. Guarda também a posição do cursor.
- Correção visual: a janela aparecia de cabeça para baixo, porque o GL do winit tem a origem embaixo. A saída agora usa `Transform::Flipped180`.
- Limitação: nenhum evento de entrada real foi injetado, porque não há ferramenta instalada (ydotool, wtype, xdotool) e não tenho permissão para instalar. O código compila e o compositor roda sem panics com um cliente GTK conectado. Falta confirmar teclado, clique e foco com um teste real.

## Ajustes do teste no desktop: título e redesenho

- A janela do winit agora tem o título "mide" e tamanho mínimo de 640x400 (`init_from_attributes`).
- O pedido de redesenho é feito logo na criação e depois de cada evento de entrada, para o winit não deixar a janela vazia.
- Log `frame: N janela(s) mapeada(s)` em nível debug, para ver cada frame com `RUST_LOG=mide=debug`.
- Barra de título, botões e duplo clique para maximizar são do desktop hospedeiro, não do mide. Isso só muda quando a barra de título própria do mide entrar (A7).

## Pedidos de janela: arrastar, maximizar e restaurar

- Confirmado no teste: a calculadora aparece dentro do mide e responde a mouse e teclado (`10×2` resultou em `20`).
- `src/compositor/state.rs`: tratados os pedidos xdg-shell que a calculadora envia pelos próprios botões. `move_request` inicia o arrasto. `maximize_request` ocupa a área da saída e guarda a posição anterior. `unmaximize_request` restaura essa posição.
- `src/compositor/input.rs`: durante o arrasto, a janela segue o cursor e o cliente não recebe o movimento. Soltar o botão esquerdo encerra o arrasto.
- Pendente: minimizar só registra no log, porque a dock (B4) ainda não existe para restaurar a janela. Redimensionar pela borda também fica para depois.
- Pendente: barra de título do próprio mide (A7). Hoje a barra vem do app, como o GTK faz.

## Popups: menus suspensos (botão ☰ da calculadora)

- O mide agora rastreia popups (`PopupManager`), posiciona cada um pela geometria pedida pelo cliente e os desenha por cima das janelas.
- Cliques vão primeiro aos popups, antes das janelas. Clicar fora de um popup fecha todos.
- Pendente: o popup não captura o teclado nem fecha sozinho ao perder o foco (grab de popup).

## Atalhos de teclado (A9 parcial) e fechar janela (A8 parcial)

- `src/compositor/config.rs`: lê `~/.config/mide/config.toml` (ou `$XDG_CONFIG_HOME/mide/config.toml`) na seção `[keybindings]`. Sem arquivo, usa os atalhos padrão.
- Padrões: `super+q` fecha a janela com foco, e `ctrl+alt+t` abre `x-terminal-emulator`.
- Ações: `close_window` e `launch:<comando>` (binário ou script, executado pelo shell com `WAYLAND_DISPLAY=mide-0`).
- Atalho casado é interceptado: a tecla não chega ao app.
- Pendente: editor de atalhos e a lista completa de atalhos de desktop, janelas e apps.

## Testes automatizados

- `cargo test`: 11 testes unitários, para os atalhos (parsing, modificadores, substituição de padrões, erros) e para a cascata de janelas.
- `tests/smoke.sh`: sobe o compositor, confere o socket, os globais Wayland, a criação da janela com uma calculadora real e a ausência de panics. Passou nesta máquina (7 de 7).
- As baterias por etapa, incluindo a checklist manual, estão em `project_plain/TESTS.md`.

## Correções a partir do teste manual (TESTS.md)

- Configuração: atalhos soltos no topo do `config.toml` agora são aceitos, além da seção `[keybindings]`. Antes eram ignorados em silêncio.
- Terminal padrão (`ctrl+alt+t`): troca para `foot`, com `x-terminal-emulator` como reserva. O gnome-terminal reaproveitava o servidor do desktop e abria a janela fora do mide.
- Teste unitário novo para o formato de atalho no topo do arquivo. Total: 12 testes.

## Atalhos principais: terminal e buscador de programas

- Padrões novos: `ctrl+shift+t` abre o terminal (`foot`, com `x-terminal-emulator` como reserva) e `ctrl+shift+space` abre o buscador de programas (`fuzzel`, depois `wofi` e `rofi`).
- Escolhidos porque não conflitam com os atalhos do desktop hospedeiro.
- O buscador é externo por enquanto. O launcher próprio do mide é a etapa B6.
- Testes: 13 unitários passando, incluindo os dois atalhos principais.

## Layer-shell (A10 parcial): buscador de programas

- `wlr-layer-shell` implementado. Superfícies de camada são mapeadas na saída e desenhadas acima das janelas (camadas Top e Overlay).
- O ponteiro chega às camadas antes das janelas. A camada que pede foco de teclado recebe o foco ao abrir.
- Confirmado com o `fuzzel`: ele cria a camada `launcher` (Top) sem erro. Antes falhava com `no layer shell interface`.
- Pendente: camadas de fundo (Background e Bottom) e a zona exclusiva da barra, que reserva espaço para as janelas.
- O `super+q` não chega ao mide: a tecla Super é capturada pelo desktop. Adicionado um log de debug (`tecla: ...`) para diagnosticar. Adicionado `ctrl+shift+q` como alternativa no config.

## Correção do foco de camadas (buscador não recebia teclas)

- Causa: o foco de teclado era dado na criação da camada, antes de o cliente ter feito o primeiro commit. Agora o foco é dado no primeiro commit, quando a camada pede foco de teclado.
- Clicar numa camada que aceita foco também dá o foco a ela.
- Quando a camada fecha (ex.: Esc no buscador), o foco volta para a janela do topo.
- Teclado virtual (`zwp_virtual_keyboard_v1`) habilitado, para ferramentas como o `wtype` digitarem nos testes automáticos.
- Confirmado: ao abrir o `fuzzel`, o log mostra `foco do teclado: camada`. Digitação e Esc ainda precisam de teste com uma ferramenta de injeção de teclas (`wtype`).

## Digitação no buscador (correção do frame callback)

- Causa: o buscador recebia as teclas, mas não redesenhava. O redesenho depende do frame callback do compositor, e o mide só enviava esse callback às janelas, não às camadas nem aos popups.
- Correção: frame callbacks agora vão também para as camadas e para os popups.
- Teste automático: `tests/smoke.sh` digita `abc` com o `wtype` no buscador e confere que ele recebe 6 eventos de tecla e faz commits depois delas. Passou (9 de 9).

## A7 parcial: barra de título do mide (decoração de servidor)

- `src/compositor/decorations.rs`: barra de 30 px acima do conteúdo, com botões fechar (vermelho), minimizar (amarelo) e maximizar (verde). A cor muda com o foco.
- O protocolo `xdg-decoration` foi implementado: o mide responde sempre com decoração de servidor. Apps que pedem essa decoração (ex.: `foot`) recebem a barra do mide.
- Clicar nos botões fecha, minimiza (só registra no log) ou maximiza. Arrastar a barra move a janela. Duplo clique alterna a maximização.
- Maximizar agora deixa o conteúdo abaixo da barra, para ela não sair da tela.
- Limitação: apps que sempre desenham a própria barra (GTK4 e libadwaita, como a calculadora) não pedem decoração de servidor. Para esses, a barra do mide não aparece.
- Pendente: texto do título. Vai precisar de uma biblioteca de fontes (ex.: `cosmic-text`).
- Testes: 17 unitários (inclui a geometria da barra e os botões). `tests/smoke.sh`: 9 de 9.

## Correção: botões da barra de título invisíveis

- Causa: o Smithay desenha a lista de elementos da frente para trás. O fundo da barra vinha antes dos botões e os cobria.
- Correção: botões primeiro, fundo depois. Barras das janelas do topo e camadas do topo também vêm primeiro na lista.
- Verificado no log: a barra é desenhada em 477 frames durante o teste com `foot`, sem pânico.

## Cantos arredondados e botões redondos

- `src/compositor/decorations.rs`: dois shaders de pixel compilados na inicialização. Um desenha retângulos arredondados (botões circulares e fundo da barra). O outro é uma máscara de canto, que pinta com a cor do fundo do desktop a região fora do arco.
- Os quatro cantos da janela (barra + conteúdo) são arredondados com raio de 12 px. Janela maximizada fica sem arredondamento.
- Botões são círculos de 12 px.
- Limitação: a máscara usa a cor sólida do fundo do desktop. Atrás de um canto arredondado aparece essa cor, e não o que está por trás de verdade. Não há sombra.
- Compilação dos shaders e desenho dos frames verificados no log, sem erro. A aparência final ainda depende de você conferir.

## Visual mais próximo do macOS

- Janela do winit sem moldura do host por padrão. A barra do próprio mide passa a ser a única. Para voltar à moldura do desktop, use `MIDE_WINIT_DECORATIONS=1`.
- Paleta clara da barra, como no macOS. Semáforo colorido com foco (vermelho, amarelo e verde) e botões cinza sem foco. Linha fina separando a barra do conteúdo.
- Raio dos cantos ajustado para 10 px.
- Atalho `ctrl+shift+escape` encerra o compositor (ação `quit`). Como a moldura do host foi removida, esse é o jeito de fechar o mide sem o terminal.
- Testes: 18 unitários. `tests/smoke.sh`: 9 de 9.
- Ainda falta para ficar parecido com o macOS: título centralizado (precisa de texto), barra de menus superior (B1), dock (B4), sombra das janelas e papel de parede.

## Correção: cantos arredondados não apareciam

- Causa: as máscaras dos cantos eram desenhadas depois da barra e do conteúdo na lista de render, que vai da frente para trás. Assim, ficavam escondidas.
- Correção: máscaras antes da barra na lista. Verificado no log: a decoração é desenhada em 417 frames com o `foot`, sem pânico.

## Profundidade: sombra, borda e brilho da barra

- Sombra suave em volta da janela, deslocada 8 px para baixo, com margem de 24 px. Ela só pinta fora do retângulo real, então não escurece o conteúdo. Mais forte quando a janela tem foco.
- Traço de 1 px seguindo os cantos arredondados, com opacidade maior quando a janela tem foco.
- Barra com brilho na metade superior e linha clara no topo, para dar volume.
- Verificado: a decoração é desenhada em 419 frames com o `foot`, sem panics e sem erro de shader.

## Botões com hover, anel e sombra limpa

- Hover no grupo de botões: ao passar o ponteiro sobre eles, aparecem × (fechar), − (minimizar) e + (maximizar), como no macOS. Só com a janela focada.
- Cada botão tem um anel fino escuro em volta do círculo, para parecer sólido.
- Sombra: alpha abaixo de 0,02 é cortado. Isso remove o padrão pontilhado da borda, que era ruído de quantização de 8 bits sobre o fundo escuro.
- Testes: 19 unitários (novo: hover do grupo). Decoração desenhada em 419 frames com o `foot`, sem panics.

## Hover por botão e apresentação da sombra

- Hover só no botão sob o ponteiro: o símbolo (× − +) aparece apenas nele, e não nos três ao mesmo tempo.
- Apresentação: o quadro agora é apresentado inteiro (`submit(None)`). Antes, só a região "danificada" era enviada, e o buffer de trás podia conter pixels antigos, o que causava o padrão pontilhado.
- Ferramenta de depuração: `MIDE_DUMP_FRAME=/caminho` salva o frame 120 como RGBA cru, para medir pixels. Os valores crus da sombra são um gradiente suave, sem pontilhado. O dump sai de cabeça para baixo por causa do `Flipped180`.
- Testes: 19 unitários (inclui o hover por botão). Decoração desenhada em 418 frames, sem panics.

## Sombra limpa, canto contínuo e animação ao maximizar

- Pontinhos brancos: medidos no quadro salvo, a sombra tinha pixels com alfa 170 em um contorno pontilhado. A causa é a mistura de camadas translúcidas sobre o fundo escuro. A sombra agora escreve cor opaca, com o escurecimento do fundo já embutido. Os pontos caíram de 1049 para 8 pixels.
- Canto: a máscara do canto calcula a mesma sombra da janela, em vez de pintar cor de fundo chapada. Assim a curva da sombra continua no canto inferior.
- Animação ao maximizar: 220 ms, desaceleração cúbica. A posição e o tamanho da moldura são interpolados, e o conteúdo do app recebe zoom. Agora as janelas são desenhadas pelo próprio mide, na ordem de z, em vez de pelo `Space`.
- Limitação: a sombra é opaca. Se outra janela estiver logo atrás, a margem de 24 px dela aparece com a cor do fundo, e não com a janela de trás. Corrigir isso exige um pipeline de sombra com fundo real.
- Limitação: só maximizar é animado. Restaurar ainda não.
- Verificado: 19 testes unitários, e o compositor roda sem panics com o `foot`. A animação não pode ser disparada daqui, porque precisa de clique.

## Redimensionar pelas bordas e cantos

- Faixa de 6 px nas bordas e cantos da janela (barra + conteúdo). Pressionar e arrastar muda o tamanho. Borda esquerda e superior também movem a janela, para o lado oposto ficar fixo.
- Tamanho mínimo de 200x120. Janela maximizada não redimensiona.
- Só a borda superior, sem canto, fica para o arrasto da barra de título.
- Testes: 21 unitários (inclui detecção de borda, canto e borda superior).
- Pendente: o cursor não muda de forma sobre a borda (ainda não há cursor próprio). Redimensionar o conteúdo é só pelo tamanho configurado, sem animação.

## Animação ao restaurar e cursor de redimensionamento

- Restaurar (desmaximizar) agora também é animado. O mide guarda o tamanho antes de maximizar e o pede de volta ao app, para a animação saber o destino.
- Cursor: sobre uma borda, a forma do ponteiro muda (horizontal, vertical ou diagonal, conforme a borda ou canto). Sobre a barra e o conteúdo, volta ao padrão. Enquanto redimensiona, a forma se mantém.
- Testes: 21 unitários. Compositor roda sem panics com o `foot`.
- Limitação: o tamanho que o app devolve pode diferir do pedido. Nesse caso a animação termina no tamanho real, com um pequeno salto.

## Estado do plano ao fechar esta etapa

- A1 a A6: concluídas (socket, renderização, teclado, ponteiro, foco, arrasto).
- A7: barra de título com botões, hover por botão, sombra, cantos arredondados, redimensionar por borda e cursor. Falta só o título em texto.
- A8: parcial. Minimizar depende da dock (B4).
- A9: parcial. Motor de atalhos e `config.toml` prontos; falta o editor e o conjunto completo.
- A10: parcial. Camadas Top e Overlay com foco e ponteiro; faltam camadas de fundo e zona exclusiva.
- A11: parcial. Sombra e animação ao maximizar e restaurar; faltam blur, transparência e efeito lâmpada.
- Próximo passo recomendado: título em texto da barra (A7), com `cosmic-text`, que já está em `RECURSES.md`.

## Título da janela em texto (completa A7)

- `src/compositor/title.rs`: o título do app é composto com `cosmic-text` (fontes do sistema, SemiBold 13 px), rasterizado para RGBA premultiplicado e enviado à GPU como buffer de memória. Fica em cache por título e foco.
- Centralizado na barra. Cinza-escuro com foco, cinza-claro sem foco, como no macOS.
- Título vem de `XdgToplevelSurfaceData` (o que o app define). Sem título, a barra fica sem texto.
- Verificado: o quadro salvo mostra "foot" centralizado. `tests/smoke.sh` e 21 unitários passam.
- Limitação: títulos longos não são cortados com reticências ainda, e o texto não se ajusta ao espaço entre os botões e a borda.

## Título longo com reticências

- O título agora é cortado para caber entre os botões e a borda direita da barra (70 px reservados em cada ponta). Quando não cabe, termina com "…".
- O corte é feito por medição: o texto perde caracteres do fim até caber. O resultado fica em cache por título, foco e largura.
- Verificado: um título longo aparece cortado em "te…", sem invadir os botões. 21 unitários passam, e o compositor roda sem panics.

## B4 (esqueleto): dock como cliente separado

- Novo programa `mide-dock` (`src/bin/mide-dock.rs`). É um cliente Wayland com janela de camada na parte de baixo da tela, feito com `smithay-client-toolkit` 0.21.
- Desenho com `tiny-skia`: faixa clara e translúcida com cantos arredondados, e os ícones dos apps fixados.
- Apps fixados em `~/.config/mide/dock.toml` (`pinned = ["org.codeberg.dnkl.foot", ...]`). Padrão: foot e calculadora. Ids são o nome do arquivo `.desktop`.
- Ícones lidos do tema (só PNG). Sem ícone, um bloco neutro.
- Clique com botão esquerdo abre o app (campos `%` do Exec são removidos).
- Mudança no compositor: o mide agora envia a configuração inicial das camadas no primeiro commit. Antes, a dock nunca desenhava.
- Verificado: a dock aparece embaixo, centralizada, com o ícone do foot. 21 unitários e tests/smoke.sh passam.
- Pendente: reordenar, fixar e desafixar arrastando; ícones SVG (exige resvg com a mesma versão de tiny-skia); lixeira e Downloads (B5); iniciar a dock sozinha com o mide.

## Auditoria visual e correções (efeitos, janelas, controles e dock)

Análise feita olhando quadros salvos do compositor (`MIDE_DUMP_FRAME`), com duas janelas sobrepostas e a dock.

- **Sombra e máscaras de canto tapavam a janela de baixo.** Estavam pintadas com cor opaca e apareciam por cima da janela de trás. Agora cada sombra e máscara recebe até quatro retângulos das janelas de baixo e não pinta sobre eles. A janela de trás aparece inteira.
- **Desenho em duas passadas:** primeiro calcula a moldura de cada janela, de cima para baixo; depois desenha, com as janelas de baixo disponíveis para a sombra.
- **Minimizar:** antes só registrava no log. Agora a janela encolhe até o centro inferior da tela, perde opacidade e sai do espaço. Restaurar (`ctrl+shift+m`) faz a animação de volta, com a moldura. Testado com um teste temporário, depois removido.
- **Ícone SVG na dock:** a calculadora aparecia como bloco cinza. Agora o SVG é renderizado com `resvg`.
- **`cargo run` com dois programas:** definido `default-run = "mide"`.
- **Dock iniciada pelo mide:** antes era preciso rodar `mide-dock` à parte.

Limitações conhecidas, que continuam:
- Só as quatro janelas mais próximas de baixo entram nos buracos da sombra. Com mais de quatro sobrepostas, a quinta leva sombra por cima.
- Restaurar minimizadas só pelo atalho; a dock ainda não lista nem restaura janelas.
- Cliques na dock e na barra não foram testados, porque não há como enviar ponteiro daqui.
- Blur, transparência e efeito lâmpada (A11) ainda não existem.
- A dock não tem sombra própria.

## Correção: janelas de apps com decoração do cliente (GTK) e deslocamento da geometria

- Causa 1: a janela da calculadora tem um deslocamento de geometria (sombra desenhada pelo próprio app). A moldura era posicionada na origem da superfície, sem esse deslocamento, e aparecia deslocada em relação ao conteúdo.
- Correção 1: a moldura e a barra se alinham à área visível (`visible_origin`). A origem da superfície continua onde o Smithay a coloca.
- Causa 2: o mide desenhava a própria barra também em apps que desenham a sua (calculadora), e isso criava dois cabeçalhos.
- Correção 2: a barra do mide só existe em janelas que pediram decoração de servidor (ex.: foot). Nas demais, a moldura é só em volta do conteúdo, com cantos e sombra, e a barra, o título e o arrasto por barra não aparecem.
- Limpeza: removido o bloco de depuração de listagem de janelas.
- Verificado no quadro: foot com barra e calculadora com cabeçalho próprio, sem sobreposição. 21 unitários e a bateria de fumaça passam.

## Autoteste de interface e correções encontradas por ele

Para testar sem depender do usuário, o mide ganhou um autoteste de ponteiro (`src/compositor/selftest.rs`): a variável `MIDE_SELFTEST` define um roteiro de passos `frame ação x y` (move, press, release, click, list, restore). O tratamento de mouse foi separado do formato de evento do winit, então os cliques simulados passam pelo mesmo código dos reais.

- `tests/scenario.sh`: sobe o mide com um roteiro, abre apps e mostra o log (e, opcionalmente, salva um quadro).
- `tests/ui.sh`: 20 cenários com resultado conferido (posição, tamanho, fechamento, popups, ordem das janelas, dock). Passam todos.

Bugs encontrados e corrigidos com o autoteste:
- **Clique deslocado na calculadora (X só fechava clicando acima e à esquerda).** No `Space` do Smithay, a posição da janela é o canto da área visível, e a superfície fica em posição menos o deslocamento da geometria. A superfície era desenhada sem esse desconto. Corrigido: desenho na mesma origem que o clique usa.
- **Janelas nascendo uma em cima da outra.** O GTK pede "desmaximizar" ao abrir, e o mide movia a janela para (48, 48). Agora desmaximizar só age em janela maximizada. A cascata voltou a funcionar.
- **Botão amarelo da barra não minimizava.** Ainda chamava o código antigo. Corrigido.
- **Arrasto pelo cabeçalho do app perdia o começo do movimento.** O arrasto agora é medido a partir do ponto onde o botão foi pressionado.
- **App sem barra do mide maximizava 30 px mais baixo.** O tamanho maximizado agora usa a altura real da barra (0 para apps com cabeçalho próprio).
- **Erro de um cliente derrubava o compositor.** O despacho de mensagens agora registra o erro e continua.

## Dock conversando com o compositor

- Canal de controle `$XDG_RUNTIME_DIR/mide-0.ctl` (`src/compositor/control.rs`): `list` devolve as janelas com app, título e estado; `activate <ids>` restaura a minimizada ou foca a aberta.
- A dock agora: foca o app já aberto em vez de abrir outro; restaura a janela minimizada do app; mostra um ponto embaixo dos apps abertos (consulta a cada 0,8 s).
- A dock deixou de redesenhar a 60 quadros por segundo: só desenha quando algo muda.

## Efeitos desligáveis

- Seção `[effects]` no `config.toml`, com `shadows`, `rounded_corners` e `animations` (todas `true` por padrão). Verificado: com tudo desligado, minimizar é instantâneo e não há sombra nem cantos.

## B4 concluída: dock completa

- Itens: os fixados (ordem salva em `~/.config/mide/dock.toml`) e, depois de um separador fino, os apps abertos que não estão fixados.
- Clique esquerdo (ao soltar): foca ou restaura o app; se não estiver aberto, abre.
- Arrastar um ícone fixado: reordena e salva ao soltar. Um arrasto não abre o app.
- Clique direito: fixa um app aberto ou desafixa um fixado, e salva na hora. Desafixado e fechado, ele sai da dock.
- A dock muda de largura sozinha conforme o número de itens.
- O autoteste ganhou o clique direito (`rclick`), e `tests/ui.sh` tem 4 cenários novos de dock, rodados com configuração temporária (não mexem no arquivo do usuário). Total: 24 cenários, todos passando.

## Sombras combinadas (corrige sombra apagada entre janelas sobrepostas)

- Antes, cada janela desenhava a própria sombra com cor opaca, e a sombra de uma janela apagava a sombra da janela de baixo perto dos cantos.
- Agora há um único fundo do desktop desenhado atrás de tudo (`desktop_element`), que calcula num shader a sombra combinada das 8 janelas de cima. As sombras se somam e nenhuma apaga outra.
- As máscaras dos cantos usam a mesma conta, então o canto continua a sombra combinada sem entalhe.
- Limitação: a sombra de uma janela não escurece a janela de baixo, só o desktop.

## Efeito lâmpada (genie)

- `src/compositor/genie.rs`: durante minimizar e restaurar, o conteúdo da janela é renderizado numa textura fora da tela e desenhado com um shader que deforma cada linha. A base afunila e desce primeiro em direção ao centro inferior (a dock); o topo vai depois.
- Duração de 420 ms (maximizar continua com 220 ms).
- Restaurar faz o caminho inverso, saindo da dock.
- Desligável com `lamp = false` em `[effects]` (volta à animação de escala).
- Verificado no quadro salvo no meio da animação: formato de funil e conteúdo na orientação certa.

## Incidente: configuração real da dock alterada por teste

- O `tests/ui.sh` usava `XDG_CONFIG_HOME=... check`, e no bash isso não exporta a variável para os programas chamados pela função. Os testes de fixar e reordenar gravaram `~/.config/mide/dock.toml` do usuário (o arquivo não existia antes).
- Corrigido: o arquivo criado por engano foi removido (a dock voltou aos padrões), a variável agora é exportada só durante a seção da dock, e a bateria falha se a configuração real mudar (trava por impressão digital do diretório).
- Total da bateria: 25 verificações, todas passando.

## Correções da rodada: ponta branca, dock, lâmpada, saída redimensionada e Ctrl+clique

- **Ponta branca no canto (bug):** a máscara de canto não pintava sobre janelas de baixo, e o canto quadrado da barra aparecia. Agora o conteúdo da janela é recortado de verdade no desenho (`src/compositor/clip.rs`): um shader de textura troca o padrão do Smithay (`override_default_tex_program`) e zera os pixels fora da moldura arredondada. A barra usa o mesmo recorte no shader dela. As máscaras de canto foram removidas. O canto mostra o que está atrás (desktop com sombra ou outra janela).
- **Dock com visual do macOS:** raio de 18 px (antes era uma pílula), vidro claro translúcido com gradiente, borda fina mais escura em cima e mais clara embaixo, brilho interno de 1 px, margens mais justas e ponto de app aberto menor.
- **Efeito lâmpada vai até o ícone do app:** a dock informa ao compositor onde está cada ícone (`icons` no canal de controle), sempre que muda. Ao minimizar e restaurar, o funil vai e volta do ícone do app naquele momento. Sem ícone, vai ao centro inferior.
- **Efeito lâmpada mais bem feito:** a janela inteira entra na textura (barra, título, botões e conteúdo), com cantos arredondados no próprio shader; curva de aceleração e desaceleração suave (antes desacelerava logo no começo e ficava brusco).
- **Janela do mide maximizada no host:** ao mudar o tamanho da saída, as camadas são reorganizadas (a dock volta ao centro inferior) e as janelas maximizadas acompanham a nova área.
- **Ctrl+clique na dock:** abre uma instância nova mesmo com o app aberto. A dock pergunta ao compositor as teclas pressionadas (`mods` no canal de controle).
- Autoteste: passos `ctrl on/off` e `resize L A`. `tests/ui.sh`: 28 verificações, todas passando.
- Limitação mantida: a sombra de uma janela ainda não escurece a janela de baixo, só o desktop (fica como aperfeiçoamento).

## Efeito lâmpada refeito

- O alvo já era o ícone certo (confirmado no log, também depois de redimensionar a saída), mas o desenho cortava o funil no meio da tela.
- Causa: o elemento de textura usava como origem o tamanho do destino (a área até a dock), maior que a textura da janela. As coordenadas passavam de 1 e o funil era cortado e distorcido. Agora a origem é a textura inteira.
- Deformação refeita em duas fases, como no macOS: (1) a base estica até o ícone e o funil se forma, com a largura de cada linha indo da largura da janela até a do ícone conforme a altura; (2) o topo desce e a janela escorre pelo funil para dentro do ícone.
- Verificado numa sequência de 5 quadros com a saída em 1280x800 (`MIDE_WINIT_SIZE=1280x800`): o funil encosta no ícone do app e a janela entra nele.
- Nova variável de teste `MIDE_WINIT_SIZE=LxA`, que abre a janela do mide já nesse tamanho.

## Barra superior (B1)

- Novo cliente `mide-bar` (`src/bin/mide-bar.rs`), aberto pelo compositor junto com a dock. É uma camada no topo, com a largura da tela, 28 px de altura e zona exclusiva: janelas novas nascem abaixo dela e maximizar ocupa só a área livre (entre a barra e o fundo).
- À esquerda, a marca do mide e o nome do app em foco (em negrito), lido do compositor pelo canal de controle e traduzido pelo nome do `.desktop`.
- À direita, o relógio (ex.: "sáb 17 out  17:27") e, se houver bateria, a porcentagem.
- Clique na marca abre o menu do sistema (camada sobreposta que fecha ao clicar fora): "Sobre este computador", "Configurações do sistema…" (desativado até B7) e "Encerrar sessão…" (encerra o mide). Itens com destaque ao passar o mouse.
- "Sobre este computador" abre `mide-about`: janela com a barra do mide mostrando versão, sistema, kernel, processador, memória, vídeo, nome do computador e tempo ligado.
- Código de desenho compartilhado entre os clientes em `src/ui/` (formas, gradientes e texto com cosmic-text).
- Janela nova recebe o foco na hora em que abre.
- Ainda não: reiniciar e desligar (não dá para testar com segurança aqui), menus do app (B2) e área de status (B3).

## Papel de parede (A12)

- Nova seção no `config.toml`:
  ```toml
  [desktop]
  wallpaper = "~/Imagens/fundo.jpg"
  ```
  Aceita PNG e JPEG. A imagem cobre a tela inteira sem distorcer (corta as sobras no centro) e se ajusta quando a saída muda de tamanho.
- Sem imagem, ou se ela não abrir, o fundo é um gradiente próprio do mide (azul profundo, violeta e um brilho quente embaixo).
- As sombras das janelas continuam sobre o papel de parede: o fundo é uma textura desenhada por um shader que também aplica a sombra combinada (`src/compositor/wallpaper.rs`).

## Janelas sempre abaixo da barra superior

- Se a barra começa depois de uma janela já aberta, a janela desce para baixo dela, e as maximizadas se ajustam à área livre.
- Arrastar uma janela para cima para na barra, como no macOS.

## Dock: medidas finais (ajustadas com o usuário)

- Ícones de 44 px, 3 px entre ícones, 7 px até a borda, 3 px a mais embaixo para o ponto de app aberto (altura 61 px), cantos de 15 px.
- Cada ícone tem a margem transparente cortada e a parte visível ajustada aos 44 px, centralizada. Antes, ícones com margem própria (como o da calculadora) deixavam um lado da dock com mais espaço que o outro.
- O separador entre fixados e abertos tem 8 px de respiro de cada lado.
- Clicar no vão entre dois ícones conta para o ícone mais próximo.
- Efeito lâmpada com 450 ms (antes 420 ms).

## Testes

- O compositor aceita `MIDE_SOCKET` (padrão `mide-0`). Os testes usam `mide-test` e `mide-smoke` e encerram só os processos com esse socket no ambiente: uma sessão do mide aberta pelo usuário não é mais fechada nem atrapalha os testes.
- Um `mide-about` de um teste anterior podia abrir no compositor do teste seguinte; agora a limpeza também o pega.
- `tests/ui.sh` roda tudo com uma configuração temporária. Antes, um clique numa janela de teste (clique direito na dock) gravou o `dock.toml` real do usuário.

## Launcher em tela cheia (B6)

- Novo programa `mide-launcher`, no estilo do Launchpad: cobre a tela com um véu escuro translúcido sobre o papel de parede e mostra todos os apps instalados numa grade (6x3 em 800x600, até 7x5 em telas grandes), com o nome embaixo de cada ícone.
- Busca no topo: é só digitar. Não diferencia maiúsculas nem acentos ("configuracoes" acha "Configurações"), procura também no nome genérico e nas palavras-chave do app, e põe primeiro quem começa com o texto digitado.
- Grupos por categoria abaixo da busca (Todos, Internet, Escritório, Gráficos, Multimídia, Desenvolvimento, Jogos...). Só aparecem os grupos que têm apps.
- Teclado: Enter abre o primeiro resultado (ou o escolhido com as setas), Esc limpa a busca e, vazia, fecha; Page Up/Down trocam de página.
- Mouse: clique num app abre e fecha o launcher; clique no vazio fecha; rolagem e os pontos embaixo trocam de página. Os pontos ficam acima da dock.
- Apps marcados para terminal abrem no foot.
- `ctrl+shift+space` abre e, com ele aberto, fecha (nova ação `toggle_launcher`, padrão no lugar do fuzzel).
- Desempenho: abre em cerca de 165 ms. Os ícones carregam numa thread separada e aparecem conforme ficam prontos; várias teclas seguidas geram um quadro só.
- O modo de desenvolvimento agora compila as dependências otimizadas (`[profile.dev.package."*"]`): abrir o launcher caiu de 5 s para menos de 0,2 s, e a dock, a barra e o compositor também ficaram mais rápidos.
- Código compartilhado novo: `src/applications/apps.rs` (lista de apps, grupos, busca), `src/applications/icons.rs` (ícones do tema, usados pela dock e pelo launcher) e `src/platform/control_client.rs` (canal de controle).
- Autoteste: passos `key`, `type` e `combo`, que passam pelo mesmo caminho de uma tecla de verdade (inclusive os atalhos).
- Efeito lâmpada com 650 ms.

## Cliques na dock e na barra não vazam para a janela de trás

- Antes, clicar na dock ou na barra por cima de uma janela também focava essa janela e, perto da borda dela, podia começar um redimensionamento. Agora barra, dock e launcher ficam com o clique só para eles.
- Uma janela no meio da animação de minimizar não recebe mais cliques. Clicar no ícone dela na dock durante a animação já traz a janela de volta (antes o clique era perdido e a janela sumia mesmo assim).

## Downloads e Lixeira na dock (B5)

- No fim da dock, depois de um separador próprio, ficam **Downloads** e **Lixeira**, com os ícones do tema do usuário (ZorinBlue-Dark aqui, com Adwaita como reserva).
- **Downloads**: clique abre um painel acima do ícone com os 8 itens mais recentes da pasta (lida de `user-dirs.dirs`), com ícone pelo tipo de arquivo, nome cortado com reticências e há quanto tempo chegou ("agora", "há 5 min", "ontem"). Clique num item abre com o app padrão; "Abrir no Gerenciador de Arquivos" abre a pasta. Clique direito: "Abrir pasta Downloads".
- **Lixeira**: o ícone muda de vazia para cheia sozinho (conferido a cada 0,8 s). Clique abre a Lixeira no gerenciador de arquivos. Clique direito: "Abrir" e "Esvaziar Lixeira…", que pede confirmação ("N itens serão apagados para sempre. Não dá para desfazer.") com "Esvaziar Lixeira" em vermelho e "Cancelar".
- Painéis com o visual dos menus do macOS: claros, translúcidos, cantos arredondados, sombra suave e destaque azul sob o mouse. Clique fora ou no mesmo ícone de novo fecha.
- Código novo: `src/storage/places.rs` (pasta de Downloads, itens recentes, Lixeira, abrir arquivos) e `load_themed_icon` em `src/applications/icons.rs`.
- Proteção nos testes: cada sessão de teste usa uma Lixeira própria (`XDG_DATA_HOME` temporário) e abrir arquivos só vai para o log (`MIDE_OPEN_DRY_RUN`).

## Rodada de ajustes pedidos pelo usuário (launcher, dock, barra, Sobre)

- **Launcher no estilo do Launchpad:** apps soltos na grade, sem a fileira de categorias. No fim ficam as pastas **Utilitários**, **Sistema** e **Outros**, como no macOS: quadrado claro translúcido com miniaturas 3x3 dos apps de dentro e o nome em negrito. Clique na pasta abre um painel no meio da tela com o nome em cima e os apps dela (com páginas, se não couberem); clique fora ou Esc fecha a pasta. Ícones maiores, que crescem com a tela (67 px em 800x600, até 96 px), véu mais leve para o papel de parede aparecer e busca arredondada. Os ícones carregam em 4 threads (todos em cerca de 0,7 s), primeiro os da primeira página e as miniaturas das pastas.
- **Launchpad na dock:** primeiro ícone da dock (quadrado claro com a grade colorida 3x3), abre e fecha o launcher.
- **Clique direito na dock sempre abre um menu de contexto:** "Abrir"/"Nova janela", "Manter na Dock"/"Remover da Dock" e, com o app aberto, "Ocultar" e "Encerrar". Antes o clique direito desafixava direto.
- **Menu de contexto nos arquivos de Downloads** (clique direito num item da pilha): "Abrir", "Mostrar na pasta", "Copiar caminho" (precisa do `wl-copy`, pacote `wl-clipboard`) e "Mover para a Lixeira" (pela especificação do freedesktop, dá para restaurar pelo gerenciador de arquivos).
- **Menus do app na barra superior (B2, parte 1):** o nome do app em foco é um menu ("Ocultar", "Encerrar") e ao lado ficam **Arquivo** ("Nova janela", "Fechar janela"), **Editar** (Desfazer, Refazer, Recortar, Copiar, Colar, Selecionar tudo, com os atalhos à direita) e **Janela** ("Minimizar", "Zoom"). Valem para qualquer app: o compositor faz a ação na janela ou envia o atalho de teclado a ela. Com um menu aberto, passar o mouse pelos títulos troca de menu.
- **Janela "Sobre este computador" redimensionável:** sem tamanho fixo (mínimo 360x300), conteúdo centralizado e textos longos cortados com reticências. Tamanho inicial maior para o processador caber.
- Novos comandos do canal de controle: `close <ids>`, `hide <ids>`, `window close|minimize|zoom`, `keys <atalho>` e `launcher`.

## Notificações (B9)

- Novo programa `mide-notifications`, iniciado pelo compositor junto com a dock e a barra. É o servidor padrão de notificações do Linux (`org.freedesktop.Notifications` no D-Bus): qualquer app que manda notificação (navegador, e-mail, `notify-send`) aparece no mide.
- Cada notificação vira um **banner no estilo do macOS** no canto superior direito, logo abaixo da barra: claro, translúcido, cantos de 16 px e sombra suave, com o ícone do app (pelo nome no tema ou por arquivo), o título em negrito, "agora" à direita e o texto em até duas linhas (com reticências).
- Os banners se empilham, o mais novo em cima, até 4. Somem sozinhos depois de 5 s; os críticos ficam até o usuário fechar; com o mouse em cima, o banner espera.
- Com o mouse em cima aparece o **×** no canto para fechar. Clique no banner aciona a ação padrão do app (quando ele tem uma). Ações extras viram **botões** no banner (ex.: "Abrir", "Ignorar"), e o app recebe a ação escolhida pelo D-Bus.
- Texto com marcação simples (`<b>`, `<i>`, links) é mostrado como texto puro.
- Rodando o mide em janela dentro do GNOME, o GNOME já é o servidor de notificações: o do mide percebe e sai sem fazer nada. Numa sessão própria do mide, ele assume.
- Código: `src/shell/notify.rs` (regras de tempo, texto e ações, com testes) e `src/bin/mide-notifications.rs` (servidor D-Bus com `zbus` e os banners). Nova dependência: `zbus`.
- Testes: `tests/scenario-dbus.sh` roda o cenário num D-Bus próprio (`dbus-run-session`); 5 verificações novas, inclusive o app recebendo a ação.

## Rodada de ajustes 2 (pedido do usuário com 6 fotos)

### Janela "Sobre" mais leve e apps sem `.desktop` na dock
- O texto (`src/ui/text.rs`) guarda as larguras já medidas: medir texto é caro e as interfaces medem os mesmos textos a cada quadro. Vale para todos os programas do mide.
- A janela "Sobre" desenha uma vez só depois de tratar os eventos pendentes: redimensionar gera muitos `configure` seguidos, e antes cada um virava um desenho.
- Janelas de apps sem arquivo `.desktop` (como a "Sobre") agora aparecem na dock com o título da janela e um ícone do tema (o de computador, para as janelas do mide). Antes, minimizada, a janela sumia sem ícone para trazer de volta. Sem `.desktop`, o menu do ícone só tem Ocultar e Encerrar (não dá para abrir outra nem manter na dock).

### Launcher com a dock e a barra por cima
- Com o launcher aberto, a dock, a barra, os menus delas e as notificações ficam por cima do fundo escurecido, como no macOS (o compositor reordena as camadas no desenho e no clique: `front_layers` em `src/compositor/state.rs`).
- A barra fica transparente, com o texto branco, enquanto o launcher está aberto (ela pergunta ao compositor com `launcher state`).
- Clicar num app, em Downloads ou na Lixeira da dock fecha o launcher (`launcher close`).
- A busca desceu (fica abaixo da barra, como na referência) e agora diz "Buscar Aplicativos".
- Rolar a roda do mouse para baixo vai para a página da esquerda; para cima, para a da direita. Clique do meio vai para a próxima página e, da última, volta para a primeira.

### Downloads e Lixeira com menu no item
- Clique direito num arquivo da lista de Downloads abre o menu dele **no ponto do clique, por cima da lista**, sem fechar a lista (Abrir, Mostrar na pasta, Copiar caminho, Mover para a Lixeira). Clique fora do menu fecha só o menu.
- Clique na Lixeira agora mostra a **lista dos itens apagados** (os 8 mais recentes, com há quanto tempo foram apagados), "Abrir no Gerenciador de Arquivos" e "Esvaziar Lixeira…". Clique direito num item apagado: **Restaurar** (volta para a pasta de onde veio; se já existir um com o mesmo nome, ganha " 2") ou **Apagar permanentemente**.
- Clique direito no ícone da Lixeira continua com Abrir e Esvaziar Lixeira….
- Por segurança, um item cujo `.trashinfo` não tem caminho absoluto não é restaurado.

### Escolher a janela pelo menu da dock
- Cada janela recebe um número fixo quando abre. Com mais de uma janela do app, o menu do clique direito lista as janelas (pelo título) no topo; escolher uma traz essa janela para frente (restaurando, se estava minimizada).
- Novos comandos do canal de controle: `windows` (lista com número, app, título e estado) e `focus <número>`.

### Prévias das janelas na dock (como no GNOME)
- Com o ponteiro parado ~0,45 s sobre o ícone de um app aberto, aparece acima da dock um painel claro com a miniatura de cada janela do app e o título embaixo. Janelas com a barra do mide ganham uma barra em miniatura, para parecer a janela de verdade. Passando de um ícone para outro com as prévias abertas, elas trocam mais rápido (0,12 s).
- A miniatura sob o ponteiro fica destacada e mostra o **×**: clicar no × fecha aquela janela; clicar na miniatura traz a janela para frente (restaurando se estava minimizada).
- O painel some quando o ponteiro sai da dock e do painel, ou com um clique em outro lugar. Qualquer clique na dock também esconde as prévias.
- Quem desenha é o compositor (`src/compositor/preview.rs`), porque só ele tem o conteúdo das janelas. A dock pede com `preview <x do ícone> <números das janelas>` e esconde com `preview hide`.

### Launcher: arrastar, criar pastas e renomear
- Segurar e arrastar um app (ou pasta) no launcher: o ícone segue o ponteiro e o lugar dele fica vazio.
  - Soltar **no meio de outro app** (o alvo ganha um quadro claro) cria uma **pasta** com os dois, como no macOS e no GNOME. O nome é o grupo dos dois apps quando é o mesmo (ex.: "Jogos"); senão, "Pasta".
  - Soltar **sobre uma pasta** põe o app nela.
  - Soltar **entre itens** ou depois do último muda a ordem.
  - Arrastando até a **borda da tela**, a página troca (no máximo uma vez a cada 0,7 s).
- Com uma pasta aberta: arrastar um app **para fora do painel** tira o app da pasta (ele fica logo depois dela); arrastar dentro do painel muda a ordem. Pasta que fica com um app só deixa de existir.
- **Renomear pasta:** clique no nome em cima do painel; ele vira um campo com cursor. Enter (ou clicar fora) salva, Esc cancela.
- A organização fica salva em `~/.config/mide/launcher.toml`. Ao abrir, apps desinstalados saem e apps novos entram no fim.
- Código: `src/shell/launcher_layout.rs` (regras de pastas, ordem e arquivo, com testes).

### Calendário no relógio
- Clique no relógio da barra abre o calendário, no estilo do macOS: a data de hoje por extenso ("sábado, 17 de outubro"), o mês ("outubro de 2026") com os botões ‹ Hoje ›, os dias da semana (D S T Q Q S S, começando no domingo) e o dia de hoje num círculo azul. Dias de outros meses aparecem apagados.
- Código: `src/shell/calendar.rs` (grade do mês, troca de mês e textos em português, com testes).

### Ícones de som, Wi-Fi, Bluetooth e bateria na barra (B3, parte 1)
- À esquerda do relógio: **som** (alto-falante com ondas pelo volume, ou × no mudo), **Wi-Fi** (leque aceso pela força do sinal, riscado quando desligado), **Bluetooth** (mais apagado quando desligado) e a **bateria** (quando o computador tem). Cada ícone só aparece se o sistema tiver aquilo.
- Clique num ícone abre um painel no estilo da Central de Controle do macOS:
  - **Som:** trilho de volume (clicar ou arrastar), interruptor "Sem som" e "Configurações de som…". Mexer no volume tira o mudo.
  - **Wi-Fi:** interruptor, redes vistas (sinal, cadeado nas redes com senha, ✓ e negrito na conectada), clique numa rede conecta (redes salvas ou abertas) e "Configurações de Wi-Fi…".
  - **Bluetooth:** interruptor, aparelhos pareados (azul e "Conectado" quando conectado), clique conecta ou desconecta, e "Configurações de Bluetooth…".
  - **Bateria:** nível, se está carregando e "Configurações de bateria…".
- Com um painel aberto, passar o mouse pelos ícones troca de painel, como nos menus.
- O estado vem de `wpctl` (som), `nmcli` (Wi-Fi) e `bluetoothctl` (Bluetooth), lidos numa thread a cada 2 s (ou na hora, depois de uma ação), para a barra nunca travar. As configurações abrem o `gnome-control-center`.
- Código: `src/platform/system.rs` (leitura e ações, com testes da leitura).
- Nos testes, `MIDE_SYSTEM_DRY_RUN` simula o estado e as ações só vão para o log: nenhum teste mexe no som, no Wi-Fi ou no Bluetooth de verdade.

## Configurações do Sistema (B7, parte 1)

- Novo programa `mide-settings`, no estilo dos Ajustes do Sistema do macOS: barra lateral cinza com as seções (ícones do tema do usuário sobre quadradinhos coloridos) e, à direita, o título e cartões brancos arredondados com as opções. A janela redimensiona e o conteúdo comprido rola com a roda do mouse.
- Seções:
  - **Wi-Fi:** interruptor e lista de redes (sinal, com senha, conectada); clique numa rede conecta.
  - **Bluetooth:** interruptor e aparelhos pareados; clique conecta ou desconecta.
  - **Som:** volume de saída (trilho com porcentagem, clicar ou arrastar) e "Sem som".
  - **Papel de parede:** miniaturas do gradiente do mide e das imagens de `/usr/share/backgrounds` (e `~/.local/share/backgrounds`), carregadas numa thread. Clique aplica **na hora**.
  - **Efeitos:** interruptores de sombras, cantos arredondados, animações e efeito lâmpada, valendo **na hora**.
  - **Atalhos de teclado:** os atalhos em uso, com a ação em português e as teclas ("Ctrl ⇧ Espaço").
  - **Sobre:** as especificações da máquina e a versão do mide.
- Abre pelo menu do mide ("Configurações do sistema…", que antes ficava desativado) e pelos links "Configurações de Wi-Fi/Bluetooth/som…" dos painéis da barra, já na seção certa (`mide-settings wifi`, `sound`...). A bateria ainda abre as configurações do GNOME.
- **Gravar sem perder comentários:** as escolhas vão para o `~/.config/mide/config.toml` com `toml_edit`, que mantém os comentários e a formatação do usuário (`src/platform/settings_file.rs`, com testes). Efeito ligado é o padrão: ao religar, a chave é apagada em vez de gravar `true`.
- **Valer na hora:** novo comando `reload` no canal de controle; o compositor relê o `config.toml` (atalhos, efeitos e papel de parede) e o papel de parede troca no quadro seguinte. Novo comando `bindings` lista os atalhos em uso.
- Código compartilhado novo: `src/shell/backdrop.rs` (ajuste de imagem à tela e gradiente padrão, usado pelo compositor e pelas miniaturas) e `src/platform/sysinfo.rs` (especificações da máquina, usado pelo "Sobre" e pelas Configurações).
- Arquivos `.desktop` dos programas do mide em `data/applications/` (Configurações do Sistema e Sobre), para o instalador copiar; com eles, as Configurações aparecem no launcher. Até lá, a dock mostra o ícone de configurações do tema para a janela delas.

## Rodada de ajustes 3 (lentidão, Configurações, roda do mouse, animações)

### Lentidão (volume e mide maximizado)
- O próprio código do mide agora compila com otimização leve em desenvolvimento (`[profile.dev] opt-level = 1`): os laços de desenho em tela cheia (menus da barra e da dock, launcher) ficaram várias vezes mais rápidos. Os ícones do launcher carregam em ~0,27 s (antes ~0,74 s).
- A barra e a dock desenham uma vez por lote de eventos (antes, cada movimento do mouse redesenhava o menu inteiro, e arrastar o volume virava dezenas de desenhos de tela cheia por segundo).
- Com a janela do mide mudando de tamanho (maximizar), o papel de parede é esticado e só é refeito no tamanho novo quando o tamanho para de mudar por 0,15 s (antes era refeito a cada passo do redimensionamento).

### Configurações sempre à mão
- Os programas abertos pelo mide recebem a pasta de dados do mide em `XDG_DATA_DIRS` e a pasta dos programas do mide no `PATH` (`child_env` em `src/compositor/main.rs`). Assim os `.desktop` do mide (em `data/applications/` no desenvolvimento, `share/mide` instalado, ou `MIDE_DATA_DIR`) aparecem no launcher e na dock, e "Manter na Dock" funciona para as Configurações.
- As Configurações do Sistema vêm fixadas na dock por padrão, como no macOS (para quem ainda não tem `dock.toml`; quem já tem fixa com clique direito → Manter na Dock).
- Ícones de app que só existem no tema do usuário (como o das Configurações) agora são encontrados: a busca de ícone de app tenta o tema padrão e depois o tema do usuário.

### Roda do mouse no launcher
- Causa: a roda do mouse chegava aos programas só como "passos" (v120), sem o valor contínuo que muitos programas leem; o launcher lia só o valor contínuo e não via nada. O compositor agora manda os dois (15 px por passo), e o launcher lê os passos.
- Rolar para baixo vai para a página da direita; para cima, para a da esquerda (um passo, uma página).

### Animações do launcher
- **Abrir:** esmaece de transparente para opaco e chega levemente ampliado (1,06 → 1,0) em 0,26 s, como o Launchpad, começando no primeiro quadro desenhado. **Fechar:** esmaece em 0,16 s (também ao abrir um app pelo launcher).
- **Carrossel ao trocar de página** (roda, botão do meio, Page Up/Down, pontos, borda ao arrastar): a página atual desliza para um lado e a nova entra pelo outro, em 0,32 s com desaceleração suave. As duas páginas são desenhadas uma vez no começo e depois só deslizam.
- **Pasta nova:** ao soltar um app sobre outro, a pasta surge crescendo com um pequeno efeito de mola (0,34 s).
- Os quadros da animação saem a cada ~16 ms só enquanto algo anima; parado, o launcher não redesenha.

### Efeito lâmpada ao abrir pela dock
- Abrir um app pela dock (clique ou Ctrl+clique) faz a primeira janela dele sair do ícone com o efeito lâmpada (o mesmo de restaurar). Abrir pelo launcher ou pelo atalho não tem o efeito.
- A dock avisa o compositor (`launching <ids>`); quando a primeira janela daquele app chega com conteúdo, a animação começa (avisos expiram em 15 s; cada janela é conferida uma vez).

### Autoteste
- Passos novos: `wheel down` / `wheel up` (roda do mouse) e `mclick x y` (botão do meio).

### Dock menor e configurável
- Ícones da dock passaram de 44 para 40 px (padrão).
- Nova seção **Dock** nas Configurações do Sistema: trilho "Tamanho dos ícones" de 32 a 64 px (Pequeno/Grande), com uma prévia da dock no tamanho escolhido. Grava `[dock] icon_size` no `config.toml` (sem a chave quando volta ao padrão de 40 px) ao soltar o trilho.
- A dock confere o `config.toml` junto com a atualização dos apps abertos (a cada 0,8 s): com o tamanho mudado, recarrega os ícones no tamanho novo e se ajusta sozinha, sem reiniciar.
- Clique direito no ícone do Launchpad: "Abrir o Launchpad" e "Ajustes da Dock…" (abre as Configurações na seção Dock), como o menu da dock no macOS.
- `settings_file` agora grava e lê números inteiros (com teste).

## Rodada de ajustes 4 (efeitos, desfoque, papéis de parede)

### Bugs corrigidos
- **Ligar e desligar efeitos não funcionava:** o `config.toml` do usuário tinha uma seção `[dock]` vazia (criada pelas Configurações), e o leitor do compositor tratava qualquer seção desconhecida como atalho e recusava o arquivo inteiro: o `reload` falhava e, ao reiniciar, o mide também recusaria o arquivo. Agora o compositor ignora seções de outros programas (teste com o caso exato), e as Configurações não deixam mais seções vazias quando uma opção volta ao padrão.
- **Pasta com mais de uma página:** a roda trocava de página sem transição. Agora tem o mesmo carrossel da grade, deslizando só dentro do painel da pasta (recortado pelos cantos arredondados dele).
- **Configurações sem barra de rolagem:** barra fina no estilo do macOS na borda direita, que só aparece quando o conteúdo não cabe, engrossa com o mouse em cima e pode ser arrastada (clique no trilho pula para o ponto).

### Desfoque (blur)
- Novo módulo `src/compositor/blur.rs` no compositor, com a técnica "dual Kawase" (a do KDE e do Hyprland): reduções pela metade e ampliações de volta, misturando vizinhos. Barato na GPU.
- **Launcher:** o fundo é o papel de parede ativo, bem desfocado (5 passadas), por baixo do véu, como o Launchpad. Calculado uma vez por papel de parede e tamanho de tela.
- **Dock:** desfoca o que estiver atrás dela (janelas e papel de parede) a cada quadro (3 passadas), recortado pelos cantos arredondados da dock: efeito de vidro fosco. Medido: o detalhe atrás da dock cai de 29 para 10 (desvio dos pixels).
- **Configurações → Efeitos:** interruptores "Desfoque na dock" e "Desfoque no launcher" (`[effects] dock_blur` e `launcher_blur`), valendo na hora.

### Papéis de parede do usuário
- A lista lê `/usr/share/backgrounds` e `~/.local/share/backgrounds` (até 60 imagens), em ordem alfabética.
- Último quadro da grade: **"+ Adicionar imagem…"**, que abre um seletor no visual do mide (folha por cima das Configurações): lugares (Imagens, Downloads, Pasta pessoal), botão "‹" para subir de pasta, pastas e miniaturas das imagens PNG/JPEG (carregadas numa thread), rolagem e Cancelar.
- Escolher uma imagem copia ela para `~/.local/share/backgrounds` (nome repetido ganha " 2") e já aplica como papel de parede.
- Imagens adicionadas mostram um **×** com o mouse em cima: tira da lista (apaga só a cópia; se era o papel de parede atual, volta para o gradiente do mide).

## Framework mide-ui (D1, parte 1)

- Novo módulo `mide::kit` (`src/kit/`): o jeito de criar apps com a interface nativa do mide, pensado para a comunidade.
- Estilo "imediato" (como o egui): o app implementa `App::view(&mut self, ui)` descrevendo a tela a cada quadro; os componentes desenham a si mesmos e respondem se foram clicados ou mudaram. Sem eventos para ligar: o estado é o próprio `struct` do app.
- Componentes: título, grupo, texto, nota, botão, botão de destaque, interruptor, trilho, campo de texto (foco, digitação, apagar, Enter), item de lista, ícone do tema, separador e espaço.
- Layout: coluna (padrão), `row` (lado a lado), `card` (cartão branco com linhas entre os itens), `page` (área com margem que rola, com a barra fina do macOS) e `sidebar` (barra lateral com seções, igual às Configurações).
- Tema (`Theme`): cores, cantos, fontes e espaçamentos num lugar só; o padrão é o tema claro do mide.
- Janela (`Window`) e execução (`run`): abre a janela com a barra do mide, cuida de mouse, roda, teclado e desenho, e redesenha só quando algo muda (e de novo quando um clique muda o estado).
- Exemplo `examples/mide-ui-demo.rs` (barra lateral, controles, lista de tarefas) e guia em português `docs/mide-ui.md`.
- Testes sem tela (desenho numa imagem em memória e mouse simulado): clique, interruptor, campo de texto com Enter e layout em coluna/linha.

## Launcher rápido (animações sem lentidão)

Medido em 1920x1080: cada quadro do launcher levava de 70 a 240 ms (4 a 14 quadros por segundo). Causas e correções:
- **Véu (gradiente de tela cheia): 63 ms por quadro.** O gradiente genérico do tiny-skia é lento em tela cheia; agora o véu é preenchido linha a linha (uma cor por linha, `fill_vertical_fast`), ~1 ms.
- **Abrir e fechar redesenhavam e ampliavam a tela inteira na CPU a cada quadro.** Agora quem anima é o compositor, na GPU: o launcher desenha uma vez e o compositor aplica o esmaecer e o zoom (1,06 → 1,0 ao abrir em 0,26 s; esmaecer e afastar de leve ao fechar em 0,17 s). O fundo desfocado esmaece junto. Fechar (Esc, clique no vazio, abrir um app, atalho, dock) passa pelo compositor, que esmaece e só depois fecha a camada.
- **Carrossel:** no começo da troca, a página nova é desenhada uma vez já no formato da tela (a antiga é o quadro que já estava na tela); cada quadro só copia as linhas deslocadas das duas, sem desenhar nada: **1,2–2,7 ms por quadro** (antes ~70 ms). Vale também dentro das pastas.
- **Ícones reduzidos a cada quadro:** agora cada ícone é reduzido uma vez para o tamanho da grade (assim que chega da thread de carregamento) e guardado.
- **Primeira troca de página:** com o launcher parado e os ícones carregados, as outras páginas são desenhadas uma vez fora da tela, para os nomes e as miniaturas já estarem prontos: a primeira troca caiu de 67 ms para ~10 ms.
- Conversão de cor para a tela mais rápida (4 bytes de uma vez) e otimização do código do mide em desenvolvimento (`opt-level = 2`).
- Resultado: quadro parado de 70 ms para 6–8 ms; carrossel a ~1,5 ms por quadro.

## Seleção no launcher com o vidro da dock
- O destaque do app selecionado (setas ou mouse) agora cobre o ícone **e o nome**, com o mesmo vidro da dock: preenchimento claro translúcido, borda mais escura em cima e mais clara embaixo e o brilho interno. O desenho do vidro virou uma função só (`mide::ui::draw::glass`), usada pela dock e pelo launcher.

## Arquivos do mide (B8) — gerenciador de arquivos estilo Finder

- Novo app `mide-files` ("Arquivos"), o primeiro app de verdade feito com o mide-ui. Atalho `data/applications/mide-files.desktop` (ícone do gerenciador de arquivos do tema; aparece no launcher e pode ser fixado na dock).
- **Barra lateral:** Favoritos (Pasta pessoal, Área de trabalho, Documentos, Downloads, Imagens, Músicas, Vídeos, pelas pastas do `user-dirs.dirs`, só as que existem) e Lugares (Computador = `/`, Lixeira). A pasta aberta fica marcada.
- **Barra de ferramentas:** voltar e avançar (histórico), nome da pasta, ícones ou lista (o modo escolhido fica marcado) e busca (filtra enquanto digita, sem diferenciar maiúsculas e acentos). Na Lixeira, o botão "Esvaziar".
- **Grade de ícones** (ícones do tema por tipo de arquivo; imagens com miniatura carregada em segundo plano, sem travar a janela) e **lista** (ícone, nome, data em português e tamanho).
- Clique seleciona (vidro do mide atrás do ícone e o nome numa pílula azul, como no Finder); duplo clique abre (pasta entra, arquivo abre no app padrão); clique no vazio tira a seleção.
- **Menu de contexto** (botão direito): no item, "Abrir", "Renomear…", "Copiar caminho" e "Mover para a Lixeira"; no vazio da pasta, "Nova pasta", "Mostrar/Esconder arquivos ocultos" e "Copiar caminho da pasta". Na Lixeira: "Restaurar" e "Apagar para sempre" (no vazio, "Esvaziar a Lixeira").
- **Renomear e Nova pasta:** a pasta nova já entra pedindo o nome; o campo vem com o nome todo selecionado (digitar substitui), Enter confirma, Esc cancela. Nome repetido, vazio ou com "/" mostra o erro.
- **Teclado:** Enter abre, Delete manda para a Lixeira (na Lixeira, apaga), Backspace sobe uma pasta, setas mudam a seleção, Ctrl+N nova pasta, Ctrl+H ocultos, Ctrl+F busca, Ctrl+R renomeia.
- O título da janela acompanha a pasta aberta (aparece na barra do mide).
- `mide-files [pasta]` abre a pasta pedida; `mide-files trash:///` abre a Lixeira.
- Pastas e a Lixeira abertas pela dock (Downloads, Lixeira, "Mostrar na pasta") agora abrem no Arquivos; se ele não estiver instalado, continua o app padrão do sistema.
- Lógica sem interface em `mide::files` (listar com pastas primeiro e ordem alfabética sem acentos, filtrar, tamanho e data em português, nome livre para "Nova pasta", criar, validar nome e renomear sem sobrescrever, favoritos).

## mide-ui (D1, parte 2): o que o Arquivos precisou

- **Menu de contexto:** `ui.context_menu(&resposta, |m| { m.item(..), m.separator(), m.danger(..) })`. Abre com o botão direito no componente, desenhado numa camada por cima de tudo (com sombra), abre para o outro lado se não couber, bloqueia cliques no que está embaixo, fecha ao escolher, ao clicar fora ou com Esc.
- **Respostas:** `double_clicked()` (dois cliques em até 450 ms no mesmo componente), `secondary_clicked()` (botão direito) e `id`.
- **Fundo:** `ui.background(ui.region())` reage ao clique e ao botão direito só onde nenhum componente está (menu do vazio da pasta).
- **Grade que quebra linha:** `ui.wrap(|ui| ...)`; **ladrilho** `ui.tile(Tile::Icon(nome) | Tile::Image(&pixmap), "nome", selecionado, tamanho)`.
- **Linha de lista** `ui.list_row(ícone, nome, &[(coluna, largura)], selecionada)`.
- **Barra de ferramentas** `ui.toolbar(|ui| ...)`, botões de ícone `ui.icon_button` e `ui.icon_toggle` (marcado), `ui.strong` (texto numa linha), `ui.push_right(largura)` (alinha o resto à direita) e `ui.sized(largura, ...)`.
- **Barra lateral com títulos de grupo** (item sem ícone) e `ui.sidebar_area` (conteúdo sem margem nem rolagem, para uma barra de ferramentas fixa em cima de uma `page`).
- **Campo de texto:** `ui.focus_next_input()` dá o foco ao próximo campo com o texto todo selecionado (digitar substitui; setas tiram a seleção); `ui.typing()` diz se há um campo com foco.
- **Teclas e atalhos:** Delete e setas em `Key`; `ui.input().shortcut("n")` para Ctrl+letra; botão direito.
- **Janela:** `ui.set_title(..)` troca o título; `ui.request_tick()` pede outro quadro em 40 ms (para trabalho em segundo plano, como miniaturas).
- O autoteste do compositor ganhou a tecla `delete`.

## Vidro líquido na dock (estilo Liquid Glass), leve

- **Shader novo no compositor** (`src/compositor/blur.rs`, composto da dock), numa passada só, a partir da distância até a borda arredondada (calculada no shader, sem texturas extras):
  - **Refração:** perto da borda, a imagem de trás é puxada para dentro como numa lente; a borda parece vidro grosso e curvo (as pontas da dock "entortam" o que está atrás).
  - **Tom adaptativo:** um pouco mais de saturação e de luz, mais forte sobre fundos escuros, para os ícones continuarem legíveis.
  - **Reflexo:** linha fina e clara na borda, mais forte do lado da luz (em cima, à esquerda), e brilho suave na faixa curva.
- Com o vidro líquido, o desfoque fica mais leve (uma passada a menos): o fundo aparece mais nítido e distorcido, como no Liquid Glass, e custa menos.
- A dock (cliente) desenha só um véu claro leve (`mide::ui::draw::glass_veil`); a borda e o reflexo vêm do compositor. Sem vidro líquido (ou sem desfoque), volta o vidro clássico (`glass`).
- **Configurações → Efeitos → "Vidro líquido"** (`[effects] liquid_glass`, ligado por padrão). Depende do "Desfoque na dock".

## Desfoque da dock mais leve

- **Desfoque só quando o fundo muda:** cada quadro calcula uma assinatura do que está atrás da dock (posição, tamanho, opacidade e conteúdo novo de cada janela); se for igual à do quadro anterior, reaproveita o desfoque pronto. Com a tela parada: **1 desfoque em 429 quadros** (antes, um por quadro). Durante animações (lâmpada, maximizar, launcher) o desfoque é refeito a cada quadro.
- **Texturas reaproveitadas:** o fundo da dock e as passadas do desfoque usam texturas guardadas entre quadros (antes, uma textura do tamanho da tela era criada a cada quadro), e só a região da dock é limpa.

## Medição de desempenho e resposta (a cada mudança)

- **`tests/perf.sh`** roda cenários típicos numa sessão de teste isolada (desktop parado, dock com menu, launcher com troca de página e busca, Arquivos navegando) e mostra mediana, p95 e máximo de: quadro do compositor (CPU), quadro da dock, menu da dock, quadro do launcher, quadro dos apps do mide-ui e **resposta** (do clique, tecla ou roda até o app enviar o quadro seguinte). Mostra também quantas vezes o vidro da dock foi refeito.
- O compositor marca cada entrada com o cliente que a recebeu e registra `resposta (apertar|soltar|tecla|roda): N ms` no próximo commit desse cliente.
- Logs de tempo (nível debug): `quadro do compositor`, `quadro da dock`, `menu da dock desenhado`, `quadro do app` (mide-ui), `quadro do launcher`.

## Rodada de desempenho (medido antes → depois)

- **mide-ui (Arquivos):** quadro de 17 ms (mediana) / 30 ms (p95) → 5 ms; resposta ao clique de 17 → 5,6 ms (p95 19,7 → 9 ms). Bancada sem tela (tela do Arquivos com 60 ícones): `view` de 6,3 → 1,0 ms.
  - Páginas e cartões desenhavam numa imagem de 4000 px de altura por quadro (~9,6 MB) e colavam com mistura de transparência; agora a imagem cobre só a parte visível, e a página copia os pixels de/para a janela (sem misturar). Página vazia: 4,8 → 0,19 ms. Também corrige conteúdo que sumia depois de 4000 px (pastas grandes).
  - Ícones e miniaturas colados com `mide::ui::draw::blit` (mistura própria, pixel opaco copiado, transparente pulado), em vez do `draw_pixmap` do tiny-skia: ~60 → ~13 µs por ícone de 64 px. Teste confere que o resultado é igual.
  - **Cache de texto** (`mide::ui::text`): cada texto (conteúdo, tamanho, peso, cor) é composto uma vez e depois só colado. Vale para todos os clientes (dock, barra, launcher, Configurações, apps). 20 rótulos: 0,86 → 0,12 ms.
  - Ícones do tema compartilhados no cache (sem cópia por desenho).
- **Launcher:** quadro de 5,5 → 3,2 ms (cache de texto).
- **Menu da dock:** primeira abertura de 32 → 3 ms. As fontes eram carregadas só no primeiro menu (~60 ms); agora carregam numa thread logo que a dock abre, já com os textos comuns compostos. O menu (camada de tela cheia, para o clique fora fechar) desenha e converte só a caixa dos painéis e avisa o compositor só da área que mudou.
- **Vidro da dock:** com a tela parada, refeito 1 vez em ~550 quadros; com o launcher aberto, de 237 → 31 vezes (só nas animações e trocas de página). Quadro do compositor: ~0,25 ms de CPU.

## Correção: sessão travando no primeiro quadro da dock

- Em ~25% das sessões, o compositor travava no terceiro quadro (o primeiro com a dock): com a dock ainda minúscula, duas passadas do desfoque tinham o mesmo tamanho (1x1) e, com as texturas reaproveitadas, usavam a mesma textura, então a GPU lia e escrevia na mesma imagem e o driver travava. Agora cada passada tem a sua textura e áreas menores que 16 px não são desfocadas. 20 de 20 sessões seguidas sem travar. Era a causa das falhas aleatórias recentes do `ui.sh`.

## Papel de parede padrão novo (formas marcadas)

- O gradiente simples deu lugar a **faixas curvas sobrepostas** sobre um céu azul-noite, do índigo ao pêssego, passando por roxo, magenta e coral (inspirado nos fundos do macOS, com desenho próprio). Cada faixa faz sombra suave na de trás, tem um brilho fino na borda e clareia perto dela (volume, como seda dobrada). Bordas sem serrilhado e pontilhado leve contra faixas no degradê.
- As formas usam a altura da tela como medida (não esticam em telas largas). Gerado uma vez por tamanho de tela, em todos os núcleos: 1920x1080 em ~77 ms. Vale para o desktop, o fundo do launcher e a miniatura nas Configurações.

## Testes em 1366x768 (resolução mais comum no Brasil)

- O mide aninhado (`cargo run`) abre em **1366x768** por padrão (`MIDE_WINIT_SIZE=LxA` muda).
- Nova bateria **`tests/res1366.sh`**: barra na largura toda, dock centralizada embaixo, launcher em tela cheia, clique na dock abre o app, janela nova abaixo da barra, maximizar ocupando a área útil, Arquivos e Configurações cabendo na tela, e capturas de tela (desktop, launcher, Arquivos, Configurações, menu da dock) em `/tmp/mide-1366` para revisão.
- `tests/perf.sh` mede em 1366x768. `tests/ui.sh` segue em 800x600 (coordenadas fixas), agora explícito no `scenario.sh`.
- Janelas de teste com tamanho fixo (`MIDE_WINIT_FIXED`): o GNOME do anfitrião (com "auto-maximizar") maximizava a janela de 1366x768 ao abrir, e as coordenadas não valiam.

## Correção: testes e apps congelando com a janela do mide escondida

- O mide aninhado só desenhava quando o anfitrião pedia (`Redraw`). Com a janela coberta ou escondida (por exemplo, o usuário trabalhando enquanto os testes rodam), o anfitrião para de pedir, e o autoteste e os apps (que esperam o aviso de quadro) congelavam. Era a outra causa das falhas aleatórias do `ui.sh`.
- Agora um relógio de reserva, depois de 100 ms sem pedido do anfitrião, avança o autoteste, termina animações e libera os apps (callbacks de quadro), sem apresentar na tela escondida. Em 10 sessões seguidas, todas completaram o roteiro, inclusive as 4 em que o anfitrião parou de pedir quadros.

## Vidro em barras, menus e notificações (regiões de vidro)

- **Regiões de vidro no compositor:** qualquer camada pede vidro (desfoque e vidro líquido) atrás de retângulos dela pelo canal de controle: `glass <camada> raio:x,y,w,h ...` (sem regiões, limpa). O compositor desenha cada região logo atrás da camada, de trás para a frente (o vidro de um menu vê a dock já com o vidro dela), com cache e texturas próprias por região: refeito só quando o que está atrás muda.
- O caso especial da dock virou a primeira região (`mide-dock`). Agora também têm vidro:
  - **barra superior** (a faixa inteira; véu claro mais leve, o texto escuro continua legível; sem vidro com o launcher aberto);
  - **menus da barra** (sistema, app, calendário, som, Wi-Fi, Bluetooth);
  - **menus da dock** (apps, Downloads, Lixeira, submenus);
  - **banners de notificação**.
- Painéis translúcidos apagam a própria sombra por baixo (`mide::ui::draw::clear_rounded`), senão o vidro ficaria acinzentado.
- No lado do cliente: `mide::control_client::Glass` (guarda o último pedido e só avisa quando muda) e `panel_glass()`; `mide::settings_file::effect(chave)` lê os efeitos com cache pela data do arquivo.
- **Configurações → Efeitos → "Vidro em barras e menus"** (`[effects] panel_glass`, ligado por padrão). A força do vidro líquido segue a chave "Vidro líquido".
- Desempenho: compositor ~0,27 ms por quadro (antes ~0,25); com a tela parada, cada região é refeita só ao aparecer.
- Próximo uso: o buscador nativo (B11) e `ui.glass_panel` no mide-ui vão pedir vidro do mesmo jeito.

## Buscador do mide (B11), estilo Spotlight, sobre vidro líquido

- Novo app **`mide-search`**, feito com o mide-ui: barra flutuante centralizada (a 20% do topo) sobre o vidro do mide, aberta com **`ctrl+space`** (ação `toggle_search` no `config.toml`, ou `search` no canal de controle). Substitui o buscador de terceiros.
- Encontra, na ordem:
  - **contas** (`2+3*4`, `(3,5*4)/2`, `2^10`; Enter copia o resultado);
  - **apps** (os que têm uma palavra começando pela busca vêm primeiro);
  - **seções das Configurações** (pelo nome e por palavras-chave: "volume" acha Som);
  - apps que só casam no meio da palavra;
  - **arquivos e pastas** das pastas pessoais (palavra começando pela busca, como o Spotlight).
- Até 8 resultados com ícone, título e detalhe (tipo ou pasta). Setas escolhem, Enter abre, Esc fecha, o atalho de novo fecha, clique fora fecha, e abrir um resultado fecha o buscador.
- O índice de arquivos (até 4 níveis nas pastas pessoais, 20 mil itens, sem ocultos) e os ícones dos apps são carregados em segundo plano: a barra abre na hora.
- Lógica sem interface em `mide::search` (contas, números em português, índice e busca de arquivos, seções das Configurações), com testes.
- Desempenho (1366x768): quadro de 7,7 ms (p95 19 ms) e resposta à tecla de 8,3 ms (p95 15 ms). Antes das otimizações abaixo: 37 ms (p95 108 ms) e 23 ms.

## mide-ui (D1, parte 3)

- **`Window::overlay(nome)`**: o app vira uma camada transparente por cima de tudo, na tela inteira e com o teclado só para ela (buscador, painéis).
- **`ui.glass_panel(x, y, largura, raio, |ui| ...)`**: painel com o vidro do mide (desfoque e vidro líquido desenhados pelo compositor atrás dele, em camadas), sombra e véu claro; a altura acompanha o conteúdo.
- **`ui.result_row(ícone, título, detalhe, selecionada)`**: linha de resultado com ícone de 28 px (nome do tema, de app ou caminho).
- **`ui.close()`** fecha o app; **`ui.provide_icon(...)`** entrega ícones carregados pelo app.
- **Ícones assíncronos:** os componentes pedem o ícone a uma thread e desenham sem ele até ficar pronto (carregar um SVG leva milissegundos). Vale para o Arquivos também.
- Desenho rápido de painéis: `mide::ui::draw::paint_rounded_solid` (véu escrito linha a linha, só a borda mistura) e `soft_shadow` (sombra calculada nos pixels da faixa de fora). Painel de vidro com 8 linhas: 25 → 3,4 ms.

## Rodada de ajustes do usuário (launcher, Arquivos, dock, barra, teclado, Configurações)

### Launcher
- **Sem piscada ao fechar:** quando o esmaecer terminava, o launcher voltava a aparecer inteiro por alguns quadros até a camada sumir. Agora fica invisível até sair.

### Arquivos
- **Lista igual ao Finder:** setinha nas pastas para abrir dentro da própria lista (também com → e ←), recuo por nível, **linhas alternadas**, cabeçalho com **Nome, Modificado, Tamanho e Tipo** que ordena ao clicar (de novo, inverte), tamanho das pastas calculado em segundo plano ("…" até ficar pronto), tipo em português ("Imagem PNG", "Documento PDF", "Pasta"...).
- **Barra lateral com ícones simples** (de uma cor só, na cor de destaque, como no Finder).
- **Menu de contexto mais completo:** Abrir, Abrir no Terminal (pastas), Renomear…, Duplicar, **Comprimir** (ou **Extrair aqui** em .zip), Copiar, Copiar caminho, Mover para a Lixeira. No vazio da pasta: Nova pasta, **Novo arquivo**, Colar (com algo copiado), Abrir no Terminal, ocultos e Copiar caminho da pasta.
- **Novo arquivo:** cria "Novo arquivo.txt" com o nome todo selecionado; digitar "notas.md" já define a extensão.
- **Compactar e extrair .zip nativos** (biblioteca `zip`, em Rust, sem programa externo), numa thread; caminhos maliciosos no .zip são ignorados.
- Atalhos: Ctrl+C copia, Ctrl+V cola (com número se o nome existir), Ctrl+D duplica.
- Lógica em `mide::files` (tipo, nomes livres, criar, duplicar, copiar, tamanho de pasta com limite, compactar, extrair), com testes.

### Dock
- **Janelas maximizadas respeitam a dock:** a dock reserva o espaço dela (zona exclusiva), como no macOS.
- **Ocultar e mostrar automaticamente** (Configurações → Dock, `[dock] autohide`): a dock desliza para fora deixando uma faixa invisível de 2 px; o ponteiro na borda de baixo a faz subir, e ela desce ao sair (não esconde com um menu aberto). As janelas usam a tela toda.
- **Menus com a ponta** apontando para o ícone de onde vieram. Corrigido também o vidro dos menus da dock, que era pedido em coordenadas erradas.

### Barra superior
- **Relógio só com a hora** por padrão. No calendário, **"Formato da hora…"** liga dia da semana, dia e mês, ano e segundos (`[clock]`).
- **Central de controle** logo à esquerda do relógio: Wi-Fi e Bluetooth, **Não perturbe** (`[notifications] dnd`; as notificações não urgentes não aparecem), **brilho da tela** (com `brightnessctl` e tela com luz de fundo), som e "Configurações do Sistema…".
- **Engrenagem** que abre as Configurações.
- **Menu do mide como o do Mac:** Sobre este computador, Configurações do Sistema…, Forçar encerrar o app, Repouso, Reiniciar…, Desligar…, Bloquear tela, Encerrar sessão…. Reiniciar, desligar e encerrar a sessão pedem confirmação num painel; nos testes nada é executado (só registrado).
- **Forçar encerrar** (comando `force_quit` no canal de controle) termina o processo do app em foco.
- Todos os menus e painéis da barra com a **ponta** apontando para o título ou ícone; painéis de vidro um pouco mais transparentes.

### Teclado
- **Teclas no estilo Mac** (Configurações → Teclado, `[keyboard] mac_style`): *(mapeamento refeito em 2026-10-20, veja "Correções" no fim)* o Alt é o ⌘ Command, o Super é o ⌥ Option e o Ctrl continua Ctrl; ⌘C, ⌘V, ⌘Espaço abre o buscador. Desligado, tudo como no PC. A lista de atalhos mostra ⌘ e ⌥ com a opção ligada.

### Configurações (agora no mide-ui)
- O app foi refeito com o mide-ui (mesmo visual, menos código) e ganhou **busca** no topo da barra lateral: acha opções pelo nome ou por palavras-chave ("volume", "esconder", "teclas") e leva à seção.
- Novas opções: "Ocultar e mostrar a Dock automaticamente", seção **Teclado** com "Teclas no estilo Mac".
- Papéis de parede em ladrilhos retangulares; "Remover da lista" pelo botão direito nas imagens adicionadas.

### mide-ui
- `switch_detail` (interruptor com explicação), `slider` avisa ao soltar (`submitted`), `sidebar_search` (busca e ícones em quadradinho colorido), `tile_wide`, `list_header` e `tree_row` (lista em árvore), ícones "symbolic" pintados na cor de destaque, `ui.wake_after` (quadro agendado, sem redesenhar à toa) e menus de contexto com a ponta no ponto do clique.

### Transparência
- Barra, menus, notificações, central de controle e buscador um pouco mais transparentes sobre o vidro.

## Ajustes: dock inteligente, ícone da central, confirmações e prévias

- **Ocultar inteligente** (como no GNOME): com "ocultar automaticamente" ligado, a dock só some quando há uma janela onde ela fica (ou uma janela maximizada); sem janela por cima, fica à mostra. O compositor responde `dock_covered` (`yes`/`no`) e a dock pergunta a cada 250 ms.
- **Respiro de 2 px** entre a janela maximizada e a dock (zona reservada = altura da dock + 2). O espaço reservado agora acompanha a mudança do tamanho dos ícones.
- **Ícone da central de controle** igual ao do macOS: em cima, pílula vazada com a bolinha cheia encostada na ponta esquerda; embaixo, pílula cheia com a bolinha vazada na ponta direita.
- **Confirmações** (reiniciar, desligar, encerrar a sessão) no centro da tela, na horizontal e na vertical.
- **Prévias da dock:** o destaque da miniatura sob o ponteiro virou vidro claro (o mesmo estilo da seleção do launcher), sem os pontinhos brancos (o fundo escuro antigo deixava aparecer as bordas claras das letras do título). Desliga junto com "Vidro em barras e menus" (fica um véu branco simples).
- **Botão de fechar nas prévias** como no GNOME: círculo escuro com × branco no canto da miniatura sob o ponteiro (vermelho com o ponteiro em cima).
- Desempenho: compositor ~0,42 ms por quadro com as prévias abertas (`tests/perf.sh previas`).
- Plano: registrada a etapa futura **D2** (apps, widgets e extensões com o mide-ui, incluindo itens novos na central de controle).

## Central de notificações (B9)

- O servidor de notificações guarda cada notificação recebida num histórico (as 50 mais novas, em `$XDG_RUNTIME_DIR/<socket>-notificacoes`, separado por sessão), inclusive as silenciadas pelo **Não perturbe**.
- Clicar no relógio abre o calendário e, embaixo, a **central de notificações**: as mais recentes em cartões (app, hora, título e a primeira linha do texto), quantas couberem na tela (até 5, com "e mais N"), e **Limpar**.
- Lógica do histórico em `mide::notify` (gravar, ler, limpar e o formato da linha, com escape), com teste.

## Correções: pontinhos no launcher e diálogo de criar no Arquivos

- **Sem pontinhos brancos ao fechar o launcher:** os ícones eram reduzidos com filtro bicúbico, que "passa do ponto" nas bordas transparentes e gera pixels com cor maior que a opacidade. Quando o compositor esmaece o launcher, esses pixels clareiam demais. Agora o filtro é bilinear e os pixels são conferidos (`mide::ui::draw::fix_premultiplied`).
- **Diálogo (modal) para Nova pasta, Novo arquivo e Renomear** no Arquivos: a janela escurece e um painel branco aparece no meio, com o nome já selecionado, **Cancelar** e **Criar**. Nada é criado antes de "Criar": Cancelar ou Esc não criam nada. Sem mudar o nome, cria "Nova pasta", "Nova pasta (1)", "Nova pasta (2)"... (e "Novo arquivo.txt", "Novo arquivo (1).txt"); com outro nome, cria exatamente com ele, sem sobrescrever (nome repetido mostra o erro no diálogo).
- **mide-ui:** `ui.modal(largura, |ui| ...)` (escurece a janela, painel centralizado, só o conteúdo do modal reage). Painéis de vidro ficam opacos em janelas comuns (o vidro desfocado de verdade só existe em camadas).
- `mide::files`: `numbered_name` ("Nova pasta (1)") e `create_named` (cria pasta ou arquivo sem sobrescrever), com testes.
- Plano: registrada a etapa **B12** (escolher nas Configurações os itens da barra superior).

## Área de trabalho com ícones (B10)

- Novo app **`mide-desktop`** (mide-ui), iniciado pelo compositor: os arquivos e pastas da pasta "Área de trabalho" (do `user-dirs.dirs`) aparecem como ícones sobre o papel de parede, em colunas de cima para baixo a partir do canto direito, como no macOS, com o nome em branco com sombra.
- Clique seleciona (vidro e nome em pílula azul), duplo clique abre (pastas no Arquivos). Botão direito no ícone: Abrir, Renomear…, Duplicar, Copiar caminho, Mover para a Lixeira. No vazio: Nova pasta, Novo arquivo, Abrir no Terminal, Mostrar no Arquivos, Mudar papel de parede…. Criar e renomear usam o mesmo diálogo (modal) do Arquivos. Teclado depois de clicar: Enter abre, Delete manda para a Lixeira, Ctrl+R renomeia.
- A pasta é conferida a cada 2 s (mudanças feitas pelo Arquivos ou pelo terminal aparecem sozinhas).
- **Compositor: camadas de fundo** (`Bottom` e `Background`, pendência do A10) desenhadas entre as janelas e o papel de parede, e recebendo ponteiro e teclado (sob demanda) quando não há janela por cima; clicar nelas fecha popups abertos. Novo comando `workarea` (área útil sem barra e dock).
- **mide-ui:** `Window::desktop(nome)` (camada de fundo), `ui.at(x, y, largura, ...)` (posição livre), `Theme::tile_text` (nome claro com sombra) e **quadros iguais não são reenviados** ao compositor (um redesenho agendado sem mudança não faz o compositor refazer o vidro de quem está na frente).
- Testes usam uma pasta de área de trabalho temporária (`MIDE_DESKTOP_DIR`), nunca a do usuário.

## Ajustes: menus, vidro na janela, papel de parede e transições

- **Ponta dos menus de contexto embaixo do item** (no Arquivos e na área de trabalho): o menu nasce logo abaixo do nome do item, com a ponta encostada nele, sem a linha da borda cortando a ponta. Sem espaço embaixo, abre para cima com a ponta no topo do item.
- **Criar dentro da pasta:** clique direito numa pasta (na grade ou na lista) mostra "Nova pasta aqui dentro" e "Novo arquivo aqui dentro"; o diálogo cria dentro dela e, na lista, a pasta se abre para mostrar o item novo.
- **Volume e brilho na central de controle:** a parte cheia da barra virou azul do mide (antes, cinza claro sobre o vidro, quase invisível).
- **Vidro da dock acompanha o papel de parede:** o papel de parede tem uma "geração" que entra na assinatura do desfoque; trocar a imagem refaz o vidro. A imagem nova é lida numa thread (sem travar quadros) e entra esmaecendo sobre a antiga em 450 ms; o vidro acompanha a transição.
- **Barra lateral de vidro no Arquivos** (acesso rápido), com a mesma transparência dos menus da barra: o compositor ganhou **vidro em janelas comuns** (`glass app:<app_id> ...` no canal de controle; a região fica logo atrás do conteúdo da janela, com os cantos coincidindo com os da janela). Com "Vidro em barras e menus" desligado nas Configurações, a barra lateral fica opaca (a janela confere a opção uma vez por segundo, sem redesenhar). Os ícones da barra lateral agora têm a cor dos ícones da barra superior (escuros; brancos no item escolhido). mide-ui: `ui.glass_sidebar()`.
- **Barra superior esmaece junto com o launcher** ao abrir e fechar (antes, trocava de uma vez).
- **Fechar janela com transição:** o compositor fotografa a janela ao pedir o fechamento e, quando ela some, a foto encolhe 6% e esmaece em 180 ms.
- **Ícones do Arquivos aparecem logo:** o pedido de ícone em segundo plano agenda quadros até o ícone chegar (antes, os ícones das pastas só apareciam ao mexer o mouse).

## Itens da barra superior (B12)

- Nova seção **Barra superior** nas Configurações (também pela busca: "barra", "ícones", "bateria"...): interruptores para Configurações (engrenagem), Som, Wi-Fi, Bluetooth, Bateria e Central de controle. O relógio fica sempre.
- Grava em `[bar]` no `config.toml` (só o que está escondido, como `gear = false`); a barra relê a cada meio segundo (o arquivo só é lido de novo quando muda) e redesenha; se o painel de um item escondido estiver aberto, ele fecha.
- `mide::settings_file`: `BAR_ITEMS`, `bar_item` e `flag` (opção ligada/desligada com padrão e cache pela data do arquivo; `effect` passou a usar ela).
- O `mide-ui` oferece `platform::media` (MPRIS, metadados, controles, capa, seek, fila e playlists opcionais) e o cartão reutilizável `kit::Ui::media_controls`; a barra usa a mesma camada de sessão/ações e oferece capa, metadados, progresso e controles em seu popover. As listas são consultadas só quando o popover abre.

## Compositor parado não desenha

- Antes, o compositor pedia um quadro novo ao anfitrião depois de cada quadro: ~60 quadros/s mesmo sem nada mudando (~4% de um núcleo com a sessão parada).
- Agora desenha só quando algo muda: pedido de um cliente (commit, janela nova ou fechada), comando no canal de controle (as consultas `list`, `dock_covered`, `launcher state` etc. não contam), entrada (mouse, teclado) ou algo em movimento (animações, launcher, papel de parede trocando, janela fechando). `State::wake` marca e acorda o laço na hora por um `ping` do calloop (sem esperar relógio).
- O relógio de reserva (anfitrião sem pedir quadros) só age com algo pendente; parado, confere a cada 100 ms.
- Com autoteste (testes), continua desenhando sem parar, porque os roteiros contam quadros. Roteiro vazio (`tests/scenario.sh ""`) é uma sessão sem autoteste, para medir o consumo parado.
- Medido (1366x768, Arquivos aberto, 10 s parado): compositor de 60 para **0–2 quadros**; sessão inteira de **4,4% para 1,0%** de um núcleo; RAM total ~158 MB (compositor ~99 MB).

## Separação da cena, da política de janelas e do backend (preparo do A13)

- Refatoração sem mudança de comportamento, para o backend DRM (A13) reaproveitar tudo sem duplicar código.
- **`src/compositor/render.rs` (cena):** o que estava em `backend_winit.rs` e não era do winit foi para cá: `MideRenderElement`, montagem das janelas, decorações, efeito lâmpada, fotos de fechar, camadas, vidro, papel de parede, `send_frames` e títulos. `Scene` guarda os recursos de GPU (shaders, lâmpada, desfoque, papel de parede, títulos); `Scene::render` desenha num alvo qualquer do `GlesRenderer`, e `Scene::moving` diz se algo está em movimento.
- **`src/compositor/backend_winit.rs`** ficou só com a janela do anfitrião, a saída, os relógios, os eventos e a apresentação (`bind`, `Scene::render`, `submit`, `send_frames`). De 892 para 222 linhas.
- **`src/compositor/wm.rs` (política de janelas):** janela nova em cascata (`map_new_window`), fechar (`request_close`, `window_closed`), arrastar (`begin_move`), maximizar e restaurar (`maximize`, `unmaximize`), minimizar e restaurar minimizada, abrir saindo da dock, alvo na dock, área útil e ajuste à área. Os handlers do `XdgShellHandler` em `state.rs` só chamam essas funções.
- **Cursor sem tipo do winit:** `input::CursorShape` (padrão e quatro formas de redimensionar) no lugar do `CursorIcon` do winit em `State`; o backend winit traduz. No DRM, o compositor vai desenhar a imagem correspondente.
- **Entrada genérica:** `input::handle_event` aceita eventos de qualquer `InputBackend` do Smithay (winit hoje, libinput no A13).
- Testes: `cargo test` (102) passando, build sem avisos.

## Editor de atalhos nas Configurações (A9)

- Regra nova do projeto: tudo é configurável pela interface; o usuário não edita arquivo. A tela Teclado deixou de mandar "editar o config.toml".
- **Configurações → Teclado → Atalhos:** clicar num atalho abre um diálogo com a combinação atual e **Gravar…**, **Remover** e **Cancelar**. Gravar: o usuário aperta a combinação nova e ela vale na hora. Combinação de outra ação: aviso "… já é usado por …" com **Substituir** ou **Gravar outra**. Sem Ctrl, Alt ou Super a combinação é recusada (tomaria uma tecla de digitar); F1–F24 podem ficar sozinhas.
- **Novo atalho…:** escolhe uma ação do mide (buscador, launcher, fechar janela, restaurar minimizada, encerrar) ou, digitando na busca, um app instalado; depois grava a combinação. Atalhos de app aparecem com o nome do app ("Abrir Foot").
- **Restaurar os padrões:** tira a seção `[keybindings]` (`settings_file::clear_section`).
- **Gravação pelo compositor:** `shortcuts capture` no canal de controle faz a próxima combinação apertada ser guardada no formato que o compositor casa (`config::combo_name`, mesma tecla sem Shift e mesma troca do modo Mac), sem disparar atalhos nem chegar ao app; Esc sozinho cancela; `shortcuts captured` devolve `waiting`, a combinação, `cancel` ou `none`; expira em 20 s (o teclado nunca fica preso). As Configurações perguntam a cada 80 ms enquanto gravam.
- **Desligar um atalho:** a ação `none` remove a combinação, inclusive um atalho padrão (trocar a combinação de um atalho grava a antiga como `none` e a nova com a ação).
- Diálogo desenhado fora da área de conteúdo (`ui.modal` no `view`), centralizado na janela.
- Testes: 5 unitários novos (107 no total) e 6 verificações novas no `tests/ui.sh` (gravar, vale no compositor, antiga desligada, gravando não dispara atalho, conflito pede confirmação, restaurar padrões).

## Backend DRM (A13): o mide direto na tela

- **`src/compositor/backend_udev.rs`:** sessão pelo libseat (acesso à placa de vídeo e à entrada sem root), placa principal do assento, DRM/KMS com o primeiro monitor conectado no modo preferido, GBM + EGL + `GlesRenderer` (o mesmo renderizador do winit, então a cena é a mesma) e `GbmBufferedSurface` com formato opaco (XRGB8888) primeiro. O quadro é entregue com o ponto de sincronização da GPU e o próximo só sai depois do vblank; parado, não desenha (`state.wake` acorda pelo `ping`).
- **Entrada pelo libinput:** mouse e touchpad por deslocamento (ponteiro preso na tela), teclado, rolagem; touchpads com toque para clicar ligado.
- **Cursor desenhado pelo mide** (`src/compositor/cursor.rs`): tema do sistema (`XCURSOR_THEME`, `XCURSOR_SIZE`, padrão `default` 24 px, com nomes antigos de reserva), seta própria se não houver tema, superfície do app quando ele pede (com hotspot), e as formas de redimensionar do mide por cima. A cena desenha o cursor só quando o backend pede (`Scene::with_cursor`); no winit, o anfitrião mostra o dele.
- **Troca de console:** Ctrl+Alt+F1…F12 (`XF86Switch_VT_n` do xkb) troca pela sessão; ao sair, tela e entrada são liberadas; ao voltar, retomadas e redesenhadas.
- **Layout do teclado do sistema:** o assento lê `/etc/default/keyboard` (ex.: `XKBLAYOUT="br"`), a não ser que `XKB_DEFAULT_LAYOUT` esteja definido. Vale também no winit.
- **Escolha do backend:** `MIDE_BACKEND=drm` ou `winit`; sem ele, DRM quando não há `WAYLAND_DISPLAY` nem `DISPLAY` (iniciado de um console de texto).
- `Scene::render` passou a devolver o ponto de sincronização (`SyncPoint`) do quadro.
- Limites: uma placa e uma tela, sem hotplug de monitor, cursor desenhado na cena (sem plano de hardware), tela redesenhada inteira a cada quadro.

## Ajustes do teste do usuário: menu de contexto, cantos ao fechar e desempenho

- **Menu de contexto sem espaço em cima nem embaixo do item** (no Arquivos, item no meio de uma lista longa): antes, o menu subia até o topo da janela, cobria o item e a ponta apontava para outra linha. Agora abre **ao lado do clique** (à direita, ou à esquerda perto da borda), centralizado na altura do clique e dentro da janela, com a ponta na lateral apontando para o item (`ui::draw::menu_arrow_side`). Com espaço, continua embaixo ou em cima. A regra ficou numa função pura (`menu_place`) com testes.
- **Cantos vivos ao fechar janela:** a foto que esmaece na transição de fechar era desenhada como textura retangular. Agora passa pelo mesmo recorte arredondado das janelas (`Clipped` sobre a textura), com o raio acompanhando a escala da animação.
- **Lentidão ao arrastar o Arquivos (investigação):** medido na GPU real do usuário (Intel Alder Lake, sessão Cinnamon/X11): o desenho de cada quadro do arraste leva 0,7 ms (mediana) e 1,9 ms (p95), com o vidro refeito a cada quadro. O compositor não é o gargalo. No modo janela, cada quadro espera ~16 ms o driver/anfitrião liberar a apresentação, e o Cinnamon ainda compõe a janela do mide no quadro seguinte: são 2 a 3 quadros entre o mouse e a tela, o que dá a sensação de arraste "pesado". No backend DRM (A13) essa camada do anfitrião não existe. No llvmpipe (sem GPU), o vidro é o efeito mais caro (p95 28 ms contra 10 ms sem vidro), relevante para máquinas sem aceleração.
- **Medição de GPU:** `MIDE_GPU_TIMING=1` espera a GPU terminar o quadro e registra "quadro na GPU"; o `tests/perf.sh` passou a usar e mostrar.

## XWayland (A14): apps X11 dentro do mide

- **`src/compositor/xwayland.rs`:** na partida, o mide inicia o `xwayland-satellite` (procurado ao lado do executável, no PATH e em `~/.cargo/bin`) no primeiro display X livre (`:1`, `:2`...; o `:0` costuma ser de outra sessão), conectado ao socket Wayland do mide. O satellite roda o Xwayland e entrega cada janela X11 como janela comum (xdg-shell): barra de título, sombra, dock e barra superior funcionam igual. O compositor continua sem código X11.
- **`DISPLAY` para os apps do mide:** `child_env` passa o display do XWayland a tudo o que o mide abre (dock, launcher, atalhos, Arquivos). Um app X11 aberto pelo mide aparece dentro dele, e não no desktop por baixo (modo janela).
- **Protocolos novos no compositor:** `wp_viewporter` (o satellite exige) e `xdg-output` (posição lógica das saídas).
- O display fica gravado em `$XDG_RUNTIME_DIR/<socket>.xdisplay` (para ferramentas e testes); um arquivo velho é apagado na partida. O satellite é encerrado com o mide; se o mide morrer, ele perde a conexão e sai sozinho.
- `MIDE_XWAYLAND=0` desliga; os cenários de teste desligam por padrão e o teste de apps X11 liga.
- Sem `xwayland-satellite` ou `Xwayland` instalados, o log avisa e o mide segue sem apps X11.

## Campo de texto completo, área de transferência e Editor de Texto (D1 e E2)

- **Campo de texto (`ui.text_input`):** cursor em qualquer posição (setas, Home, End, clique), seleção (Shift+setas, arrastar, duplo clique na palavra, Ctrl+A), Ctrl+setas e Ctrl+Backspace/Delete por palavra, digitar e colar no lugar da seleção, rolagem horizontal para o cursor ficar à vista e texto recortado dentro do campo. A lógica fica em `kit::textedit` (pura, com testes).
- **Área de transferência entre apps:** Ctrl+C, Ctrl+X e Ctrl+V nos campos usam o `wl_data_device` do Wayland (o compositor já tinha o `DataDeviceState`). Copiar oferece o texto (`text/plain;charset=utf-8`, `UTF8_STRING`...); colar lê a seleção no laço de eventos, sem travar (o dono do texto pode ser o próprio app). Logs de depuração "área de transferência: …".
- **Teclas com os modificadores do momento:** cada tecla guarda o Ctrl e o Shift de quando foi apertada (`Input::key_events`, `shortcut_shift`). Antes valia o estado no fim do quadro, e uma combinação rápida (Ctrl+End apertado e solto no mesmo quadro) virava só End.
- **Área de texto (`ui.text_area`, `kit::textarea::TextDoc`):** várias linhas com números, fonte de largura fixa (`Text::draw_mono`), linha atual destacada, setas para cima e para baixo mantendo a coluna, Page Up/Down, Ctrl+Home/End, recuo automático no Enter, Tab com 4 espaços, desfazer/refazer (Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y; digitação em sequência vira um passo só), rolagem pela roda e indicador de rolagem. Só as linhas à vista são desenhadas.
- **Editor de Texto (`mide-text`, E2):** um arquivo por janela; abre UTF-8 (recusa binário e arquivos acima de 20 MB), guarda se o arquivo usava CRLF e volta assim ao salvar; salvar escreve um temporário na mesma pasta, mantém as permissões e troca de uma vez; "Salvar como…" (Ctrl+Shift+S) num diálogo com o caminho; buscar e substituir (Ctrl+F), com anterior/próxima, substituir e substituir tudo; título com "•" e "editado" na barra quando há alterações; fechar com alterações pergunta (Salvar, Não salvar, Cancelar) pelo novo `App::close_requested`. `.desktop` próprio (aparece no launcher).
- **Arquivos de texto abrem no editor do mide:** `places::open` manda pastas para o Arquivos e arquivos de texto (`files::is_text`: extensão conhecida ou, sem extensão, conteúdo UTF-8 sem bytes nulos) para o `mide-text`; o resto continua com o app padrão do sistema.
- **Correção do compositor (foco roubado):** a cada redesenho, uma camada que aceita teclado pegava o foco. A área de trabalho (que só quer o teclado quando clicada) tirava o foco da janela recém-aberta, e o que se digitava ia para ela. Agora só camadas que exigem o teclado (launcher, buscador, menus) pegam o foco sozinhas no commit.

## Sessão de login (C2)

- **`data/wayland-sessions/mide.desktop`:** entrada "mide" para a tela de login (LightDM, GDM, greetd leem `/usr/share/wayland-sessions`). O instalador (C3) a copia.
- **`data/mide-session`:** o que a tela de login executa. Define `XDG_SESSION_TYPE=wayland`, `XDG_CURRENT_DESKTOP=mide`, `MIDE_SESSION=1`, `MIDE_BACKEND=drm` e as variáveis que fazem apps (Firefox, Qt, Electron, SDL, Java) preferirem Wayland; acha o `mide` ao lado do script, em `target/` (desenvolvimento) ou no PATH; abre um barramento de sessão próprio se a tela de login não abriu; grava o log em `~/.local/state/mide/session.log` (o anterior fica em `session.log.anterior`).
- **`src/compositor/session.rs`:** com `MIDE_SESSION=1`, o mide publica `WAYLAND_DISPLAY`, `DISPLAY` (XWayland), `XDG_CURRENT_DESKTOP` e `XDG_SESSION_TYPE` para os serviços do D-Bus e do systemd do usuário (`dbus-update-activation-environment --systemd`) e inicia os apps de inicialização automática (`~/.config/autostart` e `/etc/xdg/autostart`), com as regras do padrão: arquivo do usuário substitui o do sistema, `Hidden`, `OnlyShowIn`/`NotShowIn` (o mide se chama `mide`), `TryExec` e `X-GNOME-Autostart-enabled`. Rodando numa janela (desenvolvimento), não mexe na sessão de quem o abriu.
- **B1 conferido:** Reiniciar, Desligar e Encerrar sessão já estavam na barra com confirmação; Encerrar sessão encerra o compositor, o que numa sessão de login volta à tela de login. "Bloquear tela" chama `loginctl lock-session`, que só funciona com a tela de bloqueio (C1).
- **`tests/session-dev.sh`:** `sudo tests/session-dev.sh` instala "mide (desenvolvimento)" na tela de login apontando para o projeto; `sudo tests/session-dev.sh remover` tira.

## Correção: desenho invertido no backend DRM

- **Bug:** na sessão de verdade (DRM), o topo das janelas sumia, a barra de título ficava escura e transparente e o vidro aparecia fora do lugar. Causa: o recorte das janelas (`clip.rs`) e o da barra de título (`decorations.rs`) convertem a posição do pixel (`gl_FragCoord`) supondo a saída invertida do winit (`Transform::Flipped180`); no DRM a saída é `Normal`, e o recorte saía espelhado na vertical. O desfoque do vidro também desenhava fora da tela com a orientação do winit fixa.
- **Correção:** a orientação passou a ser do backend (`clip::set_flipped`, `clip::output_transform`): o winit inverte, o DRM não. Os shaders usam `output_height > 0` como "invertido"; o desenho fora da tela do vidro e a região de origem do desfoque seguem a mesma orientação.
- **Simulação do DRM no winit** (`MIDE_SIM_DRM=1`): a cena é desenhada sem inversão numa textura (como o buffer da tela no DRM) e copiada para a janela. Permite conferir e testar a orientação do DRM sem sair da sessão gráfica.

## Correções da primeira sessão de verdade em casa, backend sem tela e atualizar sem deslogar

- **Submenus fora da tela (Chrome "Histórico"):** o mide posicionava popups só pela geometria pedida, sem as regras do protocolo para caber na tela. Agora aplica o `constraint_adjustment` do posicionador (virar para o outro lado, deslizar, redimensionar) com a tela como limite, ao criar e ao reposicionar popups.
- **Vidro de cabeça para baixo no DRM:** o shader de composição do vidro desvirava a imagem sempre (certo só no winit). Agora segue a orientação da saída (`flip_y`).
- **Backend sem tela (`MIDE_BACKEND=headless`):** o mide desenha na GPU pelo render node (`/dev/dri/renderD128`), sem sessão, monitor nem janela, com a orientação do DRM. Os testes (`tests/scenario.sh`) usam ele por padrão: nenhuma janela de teste aparece na tela de quem usa o computador. O quadro salvo (`MIDE_DUMP_FRAME`) sai sempre na mesma ordem, em qualquer backend.
- **Mide de teste não age como sessão:** o `MIDE_SESSION` é lido e tirado do ambiente na partida (os apps abertos dentro da sessão não o herdam) e o `scenario.sh` o limpa. Antes, um mide de teste aberto de um terminal da sessão publicava o socket de teste no D-Bus/systemd do usuário e reabria os apps automáticos.
- **Atualizar sem deslogar (A16):** comandos `restart shell` e `restart all` no canal de controle, o programa `mide-ctl` (manda comandos ao mide) e o script `data/mide-update` (recompila em release e aplica; `--tudo` reinicia também o compositor). O compositor reinicia no mesmo processo (a sessão de login continua) e os apps automáticos que seguem vivos não são abertos de novo.
- Plano: registrados A15 (vários monitores e Configurações → Monitores), A16 e B13 (captura de tela).

## Grande rodada: monitores, captura de tela, menu global, animações e ajustes da dock

### Vários monitores (A15)
- **Compositor:** o backend DRM liga **todas as telas conectadas**, cada uma com o seu buffer, o seu vblank e o seu modo. Conectar e desconectar um cabo refaz as telas (udev). A cena é desenhada por tela, com a posição dela (`crate::outputs`): papel de parede por tela, janelas, popups e cursor relativos à tela, camadas na tela delas. O ponteiro passa de uma tela para a outra sem cair nos vãos.
- **Tela principal:** barra, dock, área de trabalho e launcher ficam nela; se ela muda (nas Configurações ou porque a tela saiu), eles são reabertos lá. Janelas que ficam fora de qualquer tela voltam para a principal.
- **Escala por tela** (100%, 125%, 150%, 175%, 200%): a cena é desenhada na resolução física com tudo multiplicado pela escala (recortes, cantos, vidro, sombras, títulos, prévias, cursor); os apps recebem a escala da tela (GTK, Qt, Chrome e VS Code desenham nítidos). A interface do próprio mide (mide-ui) ainda é ampliada (fica um pouco menos nítida em escalas fracionárias): desenhar o mide-ui na escala da tela fica como próximo passo.
- **`[monitors]` no config.toml:** `primary` e, por tela, `mode` (`1920x1080@60`), `scale`, `x`/`y` e `enabled`. O arranjo começa sempre em (0, 0).
- **Configurações → Monitores:** arranjo das telas em escala (arrastar; ao soltar, a tela encosta na vizinha, como no macOS; a principal tem a faixa da barra), tela ligada/desligada, "Usar como tela principal", Resolução, Frequência e Escala. "Aplicar" grava e o compositor muda na hora; "Manter estas configurações?" com contagem: sem confirmar em 15 s, volta ao que era.
- **Canal de controle:** `outputs` (lista para as Configurações) e `outputs apply`.
- **Backend sem tela com várias telas virtuais** (`MIDE_HEADLESS_OUTPUTS=1366x768,1920x1080`), para testar tudo isso sem monitores.
- **mide-ui:** `ui.dropdown` (lista de escolha) e `ui.arrangement` (arranjo de telas arrastável), `ui.paint` (desenho livre).

### Captura de tela (B13)
- App **`mide-screenshot`** (tecla **Print**, ou "Captura de Tela" no launcher): a tela congela por cima de tudo. Modos **Seleção** (arrastar), **Janela** (clicar numa janela) e **Tela inteira**. Dentro da área, desenha **seta, círculo ou quadrado** em **vermelho, branco, preto, verde, amarelo ou azul**. **Copiar** (Enter ou Ctrl+C) põe a imagem na área de transferência; **Salvar** (Ctrl+S) grava em Imagens/Capturas de tela; Esc cancela.
- Compositor: `screenshot <arquivo>` (o próximo quadro da tela principal, sem o cursor), `copy-file <tipo> <arquivo>` (imagem na área de transferência, guardada pelo compositor) e `window_rects` (janelas com a moldura, para o modo Janela).

### Menu global dos apps na barra (B2)
- A barra é o **`com.canonical.AppMenu.Registrar`** e lê os menus pelo **dbusmenu**: quando o app em foco publicou a barra de menus, os títulos depois do nome do app são os dele (submenus com recuo, marcados com ✓, atalhos à direita) e o clique chega ao app. O app em foco é achado pelo processo que registrou (o nome dele bate com o `app_id` da janela). Chamadas aos apps desistem em 300 ms (a barra nunca trava).
- Quem publica: apps que exportam o menu global pelo D-Bus — VS Code, Chrome, Firefox e LibreOffice **rodando pelo XWayland** (no Wayland puro eles não publicam), apps Qt/GTK com o módulo appmenu. Sem menu publicado, ficam os menus do mide (Arquivo, Editar, Janela).

### Animações (B14), cada uma com interruptor em Efeitos
- **Animação dos menus** (`menu_animation`): menus da barra, da dock, dos apps (popups) e os de contexto do mide-ui entram esmaecendo e descendo 6 px em 120 ms; o vidro atrás deles esmaece junto.
- **Transições suaves** (`transitions`, antes "Transições no Arquivos"): itens da pasta que abre na lista aparecem em cascata; trocar entre ícones e lista esmaece o conteúdo novo.
- mide-ui: quadros no ritmo da tela (16 ms) enquanto algo anima, 40 ms parado.

### Dock (B16) e área de transferência
- **Clique no app em foco minimiza**; com várias janelas, mostra as prévias para escolher (como o "minimize or previews" do dash-to-dock). Interruptor em Configurações → Dock.
- **Downloads e Lixeira:** depois de excluir, restaurar ou apagar um item, a lista continua aberta e atualizada; fecha com clique fora ou **Esc** (o painel da dock recebe o teclado enquanto aberto).
- **"Copiar caminho" copia de verdade** (dock, Arquivos, área de trabalho, resultado da calculadora na busca): antes dependia do programa `wl-copy` (não instalado); agora o **compositor guarda o texto** na área de transferência (`copy <texto>`), e ele continua lá mesmo que o app que copiou feche.
- **Prévias com o Launchpad aberto:** escolher uma janela fecha o launcher.

### Sessão e testes
- Sessão do mide: `xdg-desktop-portal` configurado para o desktop "mide" (`data/xdg-desktop-portal/mide-portals.conf`) e reiniciado na entrada: os apps GTK4 recebem as configurações do sistema (botões da janela, tema, fontes, cursor).
- `tests/ui.sh` passou para **1366x768** (todas as coordenadas recalibradas), com testes novos de monitores, escala, captura de tela, menu global, dock e cópia entre apps; app de teste `examples/mide-menu-teste`.

## Correções depois do primeiro uso (monitores, reinício, captura)

- **Configurações → Monitores sem modo atual:** o compositor lia o modo da tela na superfície GBM, que vinha zerado (`0x0@0`): a Frequência ficava vazia e as telas não tinham tamanho no arranjo (não dava para arrastar). Agora o modo vem da saída Wayland. Modo que não pode ser aplicado deixa a tela no modo anterior.
- **`restart all` travava:** depois de publicar o ambiente, o mide esperava o systemd reiniciar o portal, e o portal, ao subir, esperava o mide. Agora o reinício do portal é pedido sem esperar (`--no-block`).
- **Captura aberta pelo launcher saía com o launcher na imagem:** espera o launcher fechar antes de capturar.
- **Captura mais leve:** a imagem escurecida é feita uma vez; cada quadro só copia bytes (antes misturava a tela inteira a cada movimento do mouse). Medido em 1920x1080: 14–19 ms por quadro. Mostra o tamanho da área escolhida e o painel não corta mais o botão Copiar.

## Monitores do tamanho de verdade, confirmação em janelinha, pasta do launcher com transição e lâmpada na tela certa

- **Arranjo em milímetros:** as telas aparecem do tamanho físico. Vale o que o monitor informa quando é plausível; valores que são só proporção (como `160x90 mm`) são ignorados e o tamanho é estimado pela resolução. Nova opção **"Tamanho da tela"** (Automático, 13,3" a 43") para corrigir monitores que não informam (`diagonal` no `[monitors.outputs."NOME"]`). As telas são desenhadas a partir de quem encosta em quem (densidades diferentes ficam coladas no desenho) e, ao soltar, o encaixe em milímetros vira a posição lógica (`physical_layout`, `snap_physical`, com testes).
- **"Manter estas configurações?" em janelinha (modal)**, por cima da janela inteira, como os diálogos do Arquivos.
- **Pasta do launcher abre e fecha com transição** (cresce do ícone até o lugar, esmaecendo; fecha voltando ao ícone), como o launcher abrindo. Preparada uma vez (grade escurecida e o painel sobre fundo transparente); cada quadro leva 3,5–4,7 ms em 1366x768.
- **"Transições suaves"** em Efeitos (`[effects] transitions`): agrupa a pasta do launcher e as transições do Arquivos (antes "Transições no Arquivos").
- **Lâmpada na tela certa com a tela principal à direita:** a posição do ícone na dock não somava a posição da tela da dock; minimizar e abrir pela dock saíam da outra tela. Corrigido também o alvo sem ícone e o `workarea` (agora relativo à tela principal; com a principal à direita, os ícones da área de trabalho sairiam da camada).

## Atalhos de janela (como no GNOME), Alt+Tab, setas do Arquivos, nomes sem diferenciar maiúsculas e prévias com transição

- **Atalhos novos (padrão, mudam nas Configurações):** Alt+Tab e Super+Tab (alternador de janelas: painel com as miniaturas no meio da tela, cada Tab avança, Shift volta, soltar o Alt escolhe, Esc cancela; o mouse também escolhe), Super+↑ maximizar, Super+↓ restaurar, Alt+F10 maximizar/restaurar, Super+H minimizar, Super+← e Super+→ metade esquerda/direita da tela (estado "tiled" para os apps), Alt+F4 fechar, Super+D mostrar a área de trabalho, Super+A launcher, Super+L bloquear a tela. Maximizar e as metades usam a tela onde a janela está (com várias telas).
- **Setas do Arquivos** (voltar/avançar) como os outros ícones da barra de ferramentas: ícones "symbolic" na cor do texto (desativadas, na cor secundária); acompanham o tema escuro quando ele existir.
- **Nomes sem diferenciar maiúsculas** (como no macOS): com "Nova Pasta" na pasta, a sugestão é "Nova pasta (1)", e criar "nova pasta" avisa que já existe "Nova Pasta".
- **Prévias da dock e o alternador entram esmaecendo** (sobem 8 px em 160 ms), no grupo "Transições suaves".
- **Cursor nas prévias:** em cima do painel das prévias o ponteiro é do mide (seta), e a janela de trás não recebe o movimento (antes aparecia o cursor de texto do terminal).

## Refinos do launcher, vidro depois da lâmpada e terminal no estilo Mac

- **Pasta do launcher:** durante a transição, os ícones da grade somem aos poucos no fundo escurecido, no mesmo ritmo do painel crescendo (antes a grade sumia de uma vez no fim). Ao fechar, o contrário. Cada quadro mistura duas imagens prontas (grade e fundo sem a grade).
- **Bolinhas das páginas paradas:** no carrossel (launcher e pastas), só o conteúdo desliza; a linha das bolinhas fica parada, já com a página de destino acesa.
- **Vidro da janela depois da lâmpada:** o vidro (desfoque atrás da barra lateral do Arquivos) entra esmaecendo em 220 ms quando a animação termina, em vez de aparecer de uma vez (`Genie::glass_since`).
- **Teclas no estilo Mac num terminal** (foot, kitty, GNOME Terminal, Konsole e outros): o Ctrl continua Ctrl (Ctrl+C interrompe, como no Terminal do Mac) e ⌘+C/⌘+V (a tecla Windows) copiam e colam (viram Ctrl+Shift+C/V). Antes, com o estilo Mac, copiar e colar no terminal exigia Windows+Shift+C/V.

## Lista de atalhos em grupos com busca, destaque padrão nas listas e Mouse e trackpad (B7)

- **Configurações → Teclado → atalhos:** em grupos (Janelas, Launcher e busca, Apps, Sistema), com **busca pelo nome** (sem diferenciar acentos; também acha pela combinação). Nomes legíveis para as ações novas ("Alternar janelas", "Janela na metade esquerda"...) e teclas com nomes melhores (Tab, ↑ ↓ ← →, Print Screen).
- **Destaque ao passar o mouse nas listas do mide-ui** (`list_item`): a mesma pílula cinza arredondada da barra lateral (antes, um retângulo colado nas linhas, fora do padrão).
- **Configurações → Mouse e trackpad** (`[input]` no config): velocidade do ponteiro, aceleração do mouse, rolagem natural no mouse e no trackpad (ligada no trackpad por padrão, como no Mac) e toque para clicar. O backend DRM aplica pelo libinput em cada aparelho conectado e reaplica na hora quando muda (`reload` → `input_waker`).
- `settings_file`: valores decimais (`Value::Float`).

## Identidade visual, pastas do launcher em vidro líquido e correções da bateria

- **Guia de identidade visual (`docs/design.md`):** cores, tipografia, formas, vidro, estados de interação, componentes do mide-ui, menus, diálogos, movimento (durações e curvas) e lista de revisão. Seção 9, **catálogo de efeitos**: superfícies (S1–S8), tipos de efeito (Surgir, Zoom de cena, Expandir da origem, Lâmpada, Interpolar geometria, Deslizar, Cascata, Esmaecer cruzado, Encolher e sumir, Mola, Imediato), ações (A1–A16), onde cada efeito acontece hoje com o interruptor, lacunas e regras para decidir. Regra para os apps novos e padrão do mide-ui.
- **Pastas do launcher em vidro líquido** (como no macOS): o ícone da pasta e o painel aberto pedem vidro ao compositor (desfoque, refração na borda e reflexo, o mesmo da dock), e o vidro acompanha as transições (some com a grade, cresce com o painel, desliza com as páginas, segue o zoom e o esmaecer do launcher). Interruptor "Vidro líquido" (desligado, o visual antigo).
- **Fundo do launcher mais leve:** desfoque com 3 passadas (antes 5) e véu mais claro; o papel de parede continua reconhecível atrás.
- **Vidro com opacidade por região** no canal de controle (`glass <camada> raio@opacidade:x,y,w,h`), e o envio do vidro pelos clientes numa thread própria (o desenho não espera o compositor; só o pedido mais recente vai).
- **Carrossel e pasta nova do launcher com interruptor** ("Transições suaves"); antes não tinham opção.
- **Colar num app recém-aberto:** a janela nova ganhava o foco antes de criar o canal da área de transferência, e a seleção oferecida se perdia (colar não funcionava até trocar de janela). Agora a seleção é oferecida de novo no primeiro quadro da janela em foco.
- **Controle deslizante do mide-ui:** no quadro em que o botão é solto, o valor também vem da posição do ponteiro (a velocidade do ponteiro em Mouse e trackpad não era gravada ao soltar).

## Terminal e Calculadora do mide (sem foot e sem gnome-calculator)

- **Terminal (`mide-terminal`, E1), com emulador próprio escrito do zero** (`src/terminal/`, sem crate de terminal; o iTerm2 serviu de pesquisa para a arquitetura, sem cópia de código): `parser` (máquina de estados do VT500: texto UTF-8, controles, ESC, CSI com subparâmetros, OSC; DCS/APC ignorados), `screen` (grade principal e alternativa, histórico de 10 mil linhas com números absolutos estáveis, **reflow** ao mudar a largura como no iTerm2, região de rolagem, tabulações, inserir/apagar caracteres e linhas, cores de 16, 256 e RGB, negrito claro, esmaecido, invertido, sublinhado simples e duplo, riscado, caracteres largos e acentos combinados, desenho de linhas do DEC, cursor em bloco/barra/sublinhado, respostas a DA, DSR, DECRQM, XTVERSION e tamanho da janela, título e pilha de títulos, cores pelo OSC 4/10/11/12/104, copiar pelo OSC 52, pasta atual pelo OSC 7, marcas de prompt pelo OSC 133, relatórios de mouse X10 e SGR), `keys` (teclas e colar → sequências do xterm), `pty` (pseudoterminal com `rustix`, shell em sessão nova, leitura e escrita em threads) e `width` (largura dos caracteres). A janela desenha as células com o mide-ui: seleção arrastando (duplo clique: palavra, atravessando quebras; triplo: linha), Ctrl+Shift+C/V copiar e colar (⌘C/⌘V no estilo Mac), Ctrl+Shift+K limpar, Ctrl+Shift+↑/↓ prompt anterior/seguinte, Shift+PgUp/PgDn/Home/End no histórico, roda do mouse no histórico (setas nos programas de tela cheia), mouse para vim/htop (Shift seleciona mesmo assim), barra de posição ao ler o histórico, menu de contexto, título do programa (ou `--title`), `-e`, `-D` e `--working-directory=`. Fecha quando o shell termina.
- **Calculadora (`mide-calculator`, E3):** teclas redondas sobre fundo escuro, operações na cor de destaque do mide; quatro operações, %, ±, `=` repetido (2 + 3 = = dá 8), AC/C, número com vírgula e ponto de milhar, notação científica quando não cabe, "Erro" na divisão por zero. Teclado: algarismos, `+ - * /`, vírgula ou ponto, Enter, Backspace, Esc; Ctrl+C copia o resultado e Ctrl+V cola um número ("1.234,5" ou "1234.5").
- **No lugar do foot e da gnome-calculator:** `ctrl+shift+t`, "Abrir no Terminal" do Arquivos e apps de terminal do launcher abrem o Terminal do mide; a dock padrão fixa Terminal, Calculadora e Configurações. `.desktop` novos em `data/applications`.
- **mide-ui:** `Input::presses` (cada tecla crua, com o keysym, o texto e Ctrl/Shift/Alt), `Input::alt`, `Ui::waker()` (acorda a janela de outra thread, por exemplo quando chega saída do programa), `Ui::paint_text` (desenho livre com o texto do mide-ui), `Ui::copy` e `Ui::request_paste`.
- **Autoteste:** `type` e `key` aceitam algarismos e `, / - =`.

## Terminal do mide: abas, painéis, busca e perfis (inspirado no iTerm2)

- **Abas:** barra de abas quando há mais de uma (título do programa em primeiro plano ou o pedido por ele, ponto azul quando uma aba em segundo plano recebe saída, × ao passar o mouse, + para nova aba). ⌘T/Ctrl+Shift+T (com o mide-terminal em foco, o atalho global de abrir terminal vira nova aba), ⌘1…9/Alt+1…9, Ctrl+PgUp/PgDn, Ctrl+Tab, ⌘⇧[ e ⌘⇧].
- **Painéis divididos:** ⌘D/Ctrl+Shift+D lado a lado, ⌘⇧D/Ctrl+Shift+E em cima e embaixo, divisor arrastável, ⌘⌥ setas para o painel vizinho, ⌘[ ⌘] em sequência, ⌘⇧Enter amplia o painel (e volta), painéis sem foco levemente apagados. Abas e painéis novos abrem na pasta do painel em foco (lida do `/proc`, sem depender do shell). Árvore de painéis em `src/terminal/layout.rs`.
- **Busca no histórico:** ⌘F/Ctrl+Shift+F abre a barra de busca; sem diferenciar maiúsculas nem acentos e atravessando as quebras automáticas; todas as ocorrências em amarelo e a atual em laranja, "3 de 12", Enter/⌘G próxima, Shift+Enter/⌘⇧G anterior, Esc ou "Concluído" fecha.
- **Negrito e itálico de verdade** na fonte de largura fixa (`Text::draw_mono_styled`).
- **Perfis e Preferências** (⌘, ou Ctrl+Shift+, ou o menu de contexto): janela própria (`mide-terminal --preferences`) com os perfis na barra lateral; tema de cores (Claro, Escuro, Grafite, Oceano, com amostra), tamanho da fonte, cursor (bloco, barra, sublinhado) e piscar, negrito em cor clara, aviso visual do sino, tamanho do histórico, pasta das abas novas, comando ao abrir; novo, duplicar, apagar e usar como padrão. Grava em `~/.config/mide/terminal.toml` e os terminais abertos aplicam em até um segundo. `--profile nome` abre com outro perfil.
- **Fonte:** ⌘+/⌘−/⌘0 (Ctrl+Shift+=/−/0).
- **Fechar com programas rodando** (janela, aba ou painel): pergunta antes, com o nome dos programas (como o iTerm2).
- **Sino visual:** o painel pisca quando o programa toca o sino.
- **Compositor:** com o mide-terminal em foco, o ⌘ chega ao app (ele trata os atalhos do Mac) e o atalho que abre um terminal vira nova aba.
- **mide-ui:** `Input::logo`/`KeyPress::logo` (tecla Super/⌘) e `Ui::custom` (desenho livre num espaço reservado no fluxo).

## Menus do app na barra para os apps do mide-ui, e teclas presas no winit

- **mide-ui publica os menus do app na barra superior** (`src/kit/menubar.rs`): o app descreve os menus em `App::menu_bar` (grupos, itens com ação, atalho, ativo e marcado, separadores e submenus) e o mide-ui publica pelo dbusmenu e registra no registrar da barra (de novo quando a barra reinicia). O clique chega ao app em `ui.input().menu`. O menu "Janela" (Minimizar, Zoom) vem pronto (`window_menu`) e o mide-ui trata sozinho.
- **Terminal com menus de verdade na barra:** Shell (Nova janela, Nova aba, Dividir, Fechar painel/janela), Editar (Copiar, Colar, Selecionar tudo, Buscar, ocorrências, Limpar), Visualizar (fonte, Ampliar painel, prompts, início/fim do histórico), Perfis (nova aba com cada perfil, Preferências…) e Janela (abas e painéis, lista das abas). O menu do botão direito usa as mesmas ações e os mesmos nomes. Atalhos aparecem no estilo do teclado em uso.
- **Atalhos nos menus da barra mais legíveis:** com ⌘ no estilo do macOS (⌘⇧D), e PgUp/PgDn, Enter e setas.
- **Teclas presas no mide em janela (winit):** quando a janela do mide perde o foco no desktop de baixo (Alt+Tab do Cinnamon), o mide solta todas as teclas que achava apertadas. Antes o Alt ficava "preso" e cada letra chegava ao terminal como Alt+letra: o bash tocava o sino (o painel piscava) e nada aparecia.

## Terminal: vidro, cores editáveis, mais temas, abas arrastáveis e sessão restaurada

- **Transparência e vidro por perfil:** opacidade do fundo (30–100%) e "Vidro" (o compositor desfoca o que está atrás, como os painéis do mide). Um vidro só cobre a área dos painéis (vários deixavam emendas). Com o vidro desligado nas Configurações, o fundo fica só translúcido. Novo no mide-ui: `Ui::glass_behind(rect, raio)`.
- **Cores editáveis:** nas Preferências, qualquer cor do perfil (texto, fundo, cursor, seleção e as 16 básicas) em `#rrggbb`, com amostra, por cima do tema escolhido; "Usar as cores do tema" desfaz. Gravadas em `[profiles.colors]`.
- **Mais temas prontos:** Papel, Floresta, Meia-noite e Alto contraste (8 no total).
- **Abas arrastáveis:** arrastar uma aba para os lados muda a ordem.
- **Reabrir abas e painéis** (Preferências → Sessão, vale para todos os perfis): ao fechar a janela, as abas, a divisão dos painéis e a pasta e o perfil de cada painel ficam em `~/.local/state/mide/terminal-session.toml`; o Terminal aberto sem argumentos volta assim (um shell novo em cada pasta). Módulo `src/terminal/session.rs`.
- **Acabamentos:** painéis sem foco apagados com um véu da cor do fundo (antes um cinza que clareava os temas escuros); barra de abas escura com temas escuros; o aviso visual do sino respeita o perfil.
- **Abrir endereços com Ctrl/⌘+clique** (como no iTerm2): com a tecla segurada, o endereço sob o ponteiro (`https://`, `http://`, `file://`, `ftp://`, `mailto:`, mesmo quebrado em duas linhas, sem a pontuação do fim da frase) fica sublinhado e o clique abre com o app padrão (`places::open`). No botão direito sobre um endereço: "Abrir endereço" e "Copiar endereço". Detecção em `Terminal::url_at`.
- **Autoteste:** `keydown <tecla>` e `keyup <tecla>` seguram e soltam uma tecla de verdade (o `ctrl on` só vale para o compositor).

## Terminal: integração do shell, gatilhos e imagens

- **Integração do shell sem instalar nada** (`src/terminal/integration.rs`, opção por perfil, ligada por padrão): o bash abre com `--rcfile` de um script do mide (que carrega `/etc/bash.bashrc` e `~/.bashrc` antes, como o bash faria) e o zsh com um `ZDOTDIR` do mide (que volta ao do usuário e registra ganchos `precmd`/`preexec`). O script avisa o começo de cada prompt, o começo do comando e o fim com o código de saída (OSC 133 A/C/D) e a pasta atual (OSC 7). Testado com um bash de verdade num PTY.
- **Marcas dos prompts** na margem esquerda: azul quando o comando deu certo, vermelha quando falhou, cinza no prompt atual. Ctrl+Shift+↑/↓ (⌘⇧↑/↓) pulam entre elas.
- **Aviso de comando demorado:** um comando que levou mais que o escolhido nas Preferências (padrão 10 s; 5 s, 30 s, 1 min ou nunca) e terminou com a janela sem foco, ou numa aba de trás, gera uma notificação do mide ("Comando terminado" ou "Comando falhou (código N)", com o comando e o tempo). Novo: `notify::send`, e o mide-ui sabe se a janela tem o foco (`Input::focused`; ao perder o foco, os modificadores voltam a soltos).
- **Gatilhos por perfil:** texto (sem diferenciar maiúsculas nem acentos) que, quando aparece na saída, é destacado em amarelo, vira notificação (até 3 por leitura) ou faz o painel piscar. Conferidos só nas linhas que já terminaram. Preferências → Gatilhos.
- **Imagens no terminal** com o protocolo do iTerm2 (`OSC 1337;File=…;inline=1`): PNG e JPEG, tamanho automático ou em células, `px` ou `%`, mantendo a proporção e sem passar da largura; a imagem rola com o texto, some com `clear` e quando sai do histórico (até 32 guardadas). A integração do shell traz um `imgcat` (quando o sistema não tem um).

## Terminal: janela de atalho, tmux e imagens Sixel e kitty

- **Terminal de atalho (F12, como o "hotkey window" do iTerm2 e o Guake):** `mide-terminal --hotkey` desce do topo, logo abaixo da barra, com a altura escolhida nas Preferências (padrão 45% da área útil), por cima das janelas e com o teclado só para ele; o mesmo atalho esconde e mostra de novo sem perder abas nem histórico. O segundo `--hotkey` só manda "alternar" pelo socket `$XDG_RUNTIME_DIR/mide/terminal-atalho-<display>.sock` e sai. Atalho padrão F12 (Configurações → Atalhos: "Mostrar ou esconder o terminal de atalho").
- **mide-ui:** `Window::dropdown` (camada de cima com o teclado só para ela, na área útil), `Ui::input_area` (só a parte desenhada recebe cliques; o resto passa para trás) e `Ui::set_hidden` (esconder e mostrar sem fechar o app).
- **Compositor:** uma camada que se esconde (commit sem imagem) volta a esperar a configuração inicial; antes, depois de escondida ela não voltava. Só o atalho do terminal "puro" (`mide-terminal`) vira nova aba com o terminal em foco (o F12 continua global).
- **Integração com o tmux (`tmux -CC`, como no iTerm2):** o terminal reconhece o modo de controle do tmux (DCS 1000p) e cada janela do tmux vira uma aba e cada painel, um painel; a saída vem pelo `%output`, o que se digita vai como `send-keys -H`, o tamanho da área é informado com `refresh-client -C`, e o layout do tmux (`%layout-change`, `list-windows`) vira a divisão dos painéis com as mesmas proporções. Nova aba, dividir e fechar num painel do tmux viram `new-window`, `split-window` e `kill-pane`; fechar a aba fecha a janela no tmux. O painel que roda o tmux mostra um aviso, não aceita digitação e desanexa com Esc (ou Shell → Desanexar do tmux). Protocolo em `src/terminal/tmux.rs`.
- **Imagens Sixel e do kitty** (`src/terminal/graphics.rs`): Sixel com paleta RGB e HLS, repetição e faixas (o terminal anuncia o Sixel na identificação, `CSI ? 62;4;22 c`); kitty com transmissão em partes, PNG, RGB e RGBA, arquivo (`t=f`/`t=t`), mostrar, guardar e mostrar de novo (`a=T/t/p`), apagar (`a=d`), consulta (`a=q`) e respostas (`q`). As três formas de imagem (iTerm2, Sixel, kitty) usam o mesmo posicionamento e rolam com o texto. O decodificador passou a entregar DCS em pedaços (`dcs_start`/`dcs_put`/`dcs_end`) e APC inteiro.

## Terminal: perfil padrão de verdade, fonte, placeholders do kitty (imagens no Neovim)

- **Painéis seguem o perfil padrão:** um painel aberto sem perfil escolhido segue o perfil marcado como padrão, mesmo quando o padrão muda ou é editado depois (antes ele ficava preso ao perfil com que nasceu: mudar opacidade no novo padrão não mudava o terminal aberto). Quem abriu com "Nova aba com …" ou `--profile` continua preso ao escolhido.
- **Fonte do terminal:** Preferências → Aparência → Fonte, com as famílias de largura fixa instaladas (ou a padrão do sistema), além do tamanho. Novo no texto do mide-ui: `Text::set_mono_family` e `Text::monospace_families`.
- **Amostra da cor com borda** (uma cor branca não sumia no cartão branco).
- **Placeholders Unicode do protocolo do kitty** (`U=1`): o programa manda a imagem uma vez e escreve U+10EEEE com acentos (linha, coluna, byte alto do número) em cada célula; o terminal desenha ali o pedaço certo da imagem, na proporção, e ela rola, divide e funciona dentro do tmux como texto. É como o Neovim mostra imagens (`snacks.nvim`, `image.nvim`). Tabela dos 297 acentos do protocolo em `graphics.rs`; os acentos têm largura zero.
- **Neovim com `snacks.nvim`:** ele só tenta imagens em terminais que conhece (kitty, ghostty, wezterm, pelo XTVERSION). Testado com `SNACKS_KITTY=1`: a imagem aparece. Na configuração do usuário: `if vim.env.TERM_PROGRAM == "mide" then vim.env.SNACKS_KITTY = "1" end` (o certo é o snacks conhecer o mide-terminal; ver anotações).
- **Letras em itálico e negrito cortadas** (com temas que pintam o fundo de toda célula, como no Neovim): o fundo de cada célula era pintado depois da letra anterior e apagava o pedaço dela que passa da célula ("nada" virava "naaa", "NORMAL" virava "NCRMAL"). Agora o painel pinta todos os fundos primeiro e todas as letras depois.

## Bloqueio de tela (C1)

- **Compositor (`src/compositor/lock.rs`):** atende o protocolo `ext-session-lock-v1`. Com a tela bloqueada, a cena desenha só a tela de bloqueio de cada saída (sem ela, um fundo escuro: nada de trás aparece nem por um quadro), o teclado vai só para a primeira tela de bloqueio do programa e o mouse só alcança a tela de bloqueio da saída onde está; nenhum atalho do mide funciona, só trocar de console (Ctrl+Alt+Fn). Se o programa de bloqueio fechar ou cair, a tela continua bloqueada e o mide abre outro.
- **Quem bloqueia:** Super+L (agora abre o `mide-lock`, antes chamava o `loginctl` sem ninguém atender), o logind (`loginctl lock-session` e antes de suspender, sinais `Lock` e `PrepareForSleep`) e o tempo sem uso (`[lock] idle_minutes`, padrão 5) — esses dois só na sessão de verdade (DRM); num mide em janela quem bloqueia é o desktop de baixo (`MIDE_LOCK_IDLE=1` liga mesmo assim).
- **App `mide-lock` (mide-ui):** papel de parede desfocado e escurecido, relógio e data, a inicial e o nome de quem usa, campo de senha (novo no mide-ui: `Ui::password_input`, com bolinhas e sem copiar); a senha é conferida pelo PAM numa thread (interface própria com a `libpam.so.0`, sem crate e sem o pacote de desenvolvimento), com o serviço `mide-lock` (arquivo em `data/pam/mide-lock`) ou o `login`; senha errada mostra "Senha incorreta" e o campo balança. Novo no mide-ui: `Window::lock` (tela de bloqueio em todas as saídas; a interface na primeira) e `Ui::unlock`.
- **Configurações → Bloqueio de tela:** bloquear após (nunca, 1, 2, 5, 10, 15, 30 minutos), bloquear ao suspender e "Bloquear agora".

## Bloqueio de tela: apagar a tela, ociosidade e todos os monitores

- **Apagar a tela (`[lock] blank_minutes`, padrão 10):** depois do tempo sem uso (ou 1 minuto com a tela bloqueada), o DRM desliga os monitores pela propriedade DPMS dos conectores e para de desenhar; qualquer tecla, clique ou movimento liga de novo e recomeça os quadros. No mide em janela e sem tela, "apagada" é preto. Configurações → Bloqueio de tela → "Apagar a tela após".
- **`ext-idle-notify-v1`:** programas (como o swayidle) sabem quando o usuário está ocioso.
- **`idle-inhibit`:** um programa que pede (vídeo tocando no navegador ou no mpv) impede bloquear e apagar enquanto a superfície dele existe.
- **Tela de bloqueio em todos os monitores:** o mide-ui desenha a mesma tela do app em cada monitor (sem entrada nos outros; as teclas vão para o primeiro).
- **Testes de tempo sem uso:** `MIDE_IDLE_UNIT=seconds` conta os minutos da configuração como segundos; `MIDE_LOCK_IDLE=1` liga o bloqueio por tempo fora da sessão de verdade.

## Otimizações do DRM (A17)

- **Só o que mudou é redesenhado:** a cena usa a idade do buffer (`next_buffer` do GBM; no backend de teste, 1 depois do primeiro quadro) e o rastreador de dano do Smithay. Para isso funcionar, os elementos do compositor mantêm a mesma identidade entre quadros: as decorações (`decorations::stable`: o n-ésimo elemento de cada programa no quadro de cada tela reaproveita o anterior e só conta como mudado se a área ou os uniformes mudarem), o vidro (identidade nova só quando o desfoque é refeito) e o papel de parede (identidade nova quando a textura ou as sombras mudam). O `TextureShaderElement` do Smithay cria um `Id` novo a cada criação; `clip::Keyed` guarda o `Id` escolhido. Parado, o dano é 0%; mexer uma janela redesenha só a área dela.
- **Áreas mudadas para o kernel (FB_DAMAGE_CLIPS):** nos monitores externos vão só os retângulos que mudaram; na tela do notebook (eDP/LVDS/DSI) vai a tela inteira, porque com PSR2 (Intel) ela atualizaria só uma faixa.
- **Cursor no plano de hardware:** a imagem do tema vai para um buffer do tamanho do plano do cursor (`drmGetCap` CURSOR_WIDTH/HEIGHT) com `set_cursor2` e `move_cursor`; cursores de app (superfície), imagens grandes demais ou um driver que recusa voltam ao cursor desenhado na cena. Mexer o mouse sem mudar a forma do cursor, sem arrastar e fora das barras de título (onde os botões acendem) só move o plano, sem quadro novo.
- **Para voltar atrás na sessão:** `MIDE_SW_CURSOR=1` (cursor desenhado na cena) e `MIDE_FULL_DAMAGE=1` (tela inteira a cada quadro).
- **Medido (`tests/perf.sh`, todos os cenários, 1366x768, backend de teste; mediana por quadro do compositor, `MIDE_FULL_DAMAGE=1` → atual):** desktop, dock, launcher e buscador: CPU 0,9 → 0,26 ms e GPU 2,2 → 0,32 ms; prévias: CPU 1,42 → 0,50 e GPU 3,62 → 0,56 ms; arquivos: CPU 1,21 → 0,43 e GPU 3,09 → 0,49 ms. Os máximos (~50–70 ms) são o primeiro quadro, iguais nos dois modos. Os quadros dos apps não mudam (são do cliente).

## Correções (2026-10-20, bugs vistos na sessão de verdade)

- **Clique não atravessa janelas:** a barra de título e as bordas de redimensionar só valem para a janela de cima no ponto (moldura ou área de entrada dela) e nunca sobre um popup. Antes, um clique num app com barra própria (Chrome) em cima da barra de título de uma janela de trás subia essa janela.
- **Janelas escondidas pelo app:** pelo xdg-shell, um buffer nulo esconde a janela sem fechar (o Chromium/Brave fazem isso). O mide tira a janela da tela e da lista, passa o teclado para a de cima e, quando o app refaz o começo, manda o configure inicial de novo e a janela volta onde estava. Antes, a janela escondida continuava "aberta" e, ao voltar, o app esperava o configure para sempre.
- **Launcher, páginas dentro da pasta:** no carrossel, o vidro do painel da pasta (que fica parado) ia recortado na faixa que desliza, e o compositor desenhava a borda e os cantos desse vidro nos limites dela: o painel aparecia com duas molduras durante a animação.
- **Estilo Mac refeito (pedido do usuário):** o Ctrl continua Ctrl; o **Alt (esquerdo) é o ⌘** e o **Super é o ⌥**; o Alt da direita continua AltGr (acentos e símbolos do ABNT2). Nos apps, o ⌘ chega como Ctrl (⌘C, ⌘V, ⌘L) e o ⌥ como Alt; no terminal, o ⌘ chega como Super (⌘C copia, Ctrl+C interrompe). Os atalhos do mide veem o ⌘ como Super (⌘Tab troca de janela) e também valem os com Ctrl pelo ⌘ (⌘Espaço). ⌘A, ⌘D, ⌘L e ⌘ com setas ficam com o app. **Bloquear no estilo Mac: Ctrl+⌘+Q** (atalho padrão novo `ctrl+super+q`); Ctrl+L e ⌘L não bloqueiam. O soltar de cada tecla usa a mesma troca do apertar (nada fica preso se o foco muda entre app e terminal). Antes, o estilo Mac trocava Super e Ctrl: o Ctrl+L físico bloqueava a tela e Ctrl+S/Ctrl+C da captura de tela não funcionavam.
- **Tela de bloqueio rápida:** o fundo (papel de parede desfocado e escurecido) é do compositor, na GPU, com o desfoque guardado por tela; o mide-lock desenha só relógio, avatar e campo, e os outros monitores são redesenhados uma vez por segundo (relógio). Resposta por tecla em 1920x1080: de 35–47 ms para 7–16 ms.
- **Senha certa que não desbloqueava (dois monitores):** o kit desenha a tela de bloqueio dos outros monitores com o mesmo `view`, e era ele que às vezes lia a resposta do PAM; o pedido de desbloqueio feito ali era descartado. Agora as cópias (`Ui::mirror`) não leem a resposta, e um desbloqueio pedido em qualquer uma vale.
- **Nada da sessão atrás da tela de bloqueio:** o `space::render_output` do Smithay acrescentava as camadas da tela (barra, dock, área de trabalho) por baixo dos elementos do mide; na tela bloqueada elas apareciam (antes escondidas pelo fundo opaco do mide-lock, mas visíveis nos primeiros quadros depois de bloquear). O mide desenha pelo rastreador de dano direto, só com os próprios elementos (no uso normal, as cópias ficavam atrás do papel de parede: trabalho a menos). O alfa passado era a escala da tela.
- **Tela que não acendia depois de apagar:** depois do DPMS ligar de novo, o estado do CRTC é reavaliado (`reset_state`) e o próximo quadro refaz o modo.
- **Captura de tela:** avisa por notificação quando salva (com o caminho), copia ou falha; grava em Imagens/Capturas de tela como `Captura de tela AAAA-MM-DD HH-MM-SS.png` (a pasta é criada).

## Tema de ícones do mide (B15, etapa 1)

- **Fork do WhiteSur:** `github.com/fabioaacarneiro/mide-icons` (o original, de Vince Liuice, GPL-3, fica só como fonte: nada é enviado a ele). As mudanças do mide ficam em `mide/` no fork: `build_icons.py` gera os ícones próprios (SVG à mão, com a sombra e o quadrado do próprio WhiteSur, para o mesmo acabamento), `apply.py` aplica as trocas (reaplicável depois de trazer versões novas do original) e o `README.md` lista o que mudou.
- **Sem desenhos da Apple:** o logo da Apple (`start-here`, todos os tamanhos) e a maçã do iMac viram a marca do mide (anel com ponto); o rosto do Finder vira a pasta do tema sobre um quadrado claro; a bússola do Safari, um globo; o "A" da App Store, uma sacola; a engrenagem das Preferências do Sistema, três controles deslizantes; o Terminal, uma tela com ❯ e cursor em bloco; o TextEdit, uma folha com linhas; a Captura de Tela, uma seleção tracejada com a mira; o ícone padrão de app, quatro blocos; o "A" das pastas de modelos, um documento. Os atalhos do tema seguem (Nautilus, Nemo, Dolphin, gnome-control-center, Konsole, gedit...).
- **Apps do mide com nomes próprios:** `mide-terminal`, `mide-text`, `mide-files`, `mide-settings`, `mide-screenshot`, `mide-calculator`, `mide-about` nos `.desktop`; sem o tema, caem nos nomes genéricos (`icons::generic_name`).
- **Busca:** com o tema `mide` instalado, ele vem antes do `hicolor` (os apps de terceiros ganham a versão no estilo do tema, como no GTK); depois o `hicolor` e os temas do usuário.
- **Instalação:** o `mide-update` baixa o fork na versão de `data/icons.version`, instala `mide`, `mide-light` e `mide-dark` em `~/.local/share/icons` (sem `-a` e sem `-p`) e copia os ícones dos apps do mide para o `hicolor` (aparecem em menus de outros ambientes). Só reinstala quando a versão muda; sem rede, avisa e segue.

## Tema de ícones do mide (B15, etapas 2 e 3)

- **Etapa 2, revisão completa:** as 1.446 imagens de apps do WhiteSur foram conferidas uma a uma. Ganharam desenho próprio, no mesmo acabamento, todas as recriações de apps da Apple encontradas: Calendário, Relógio, Contatos, Música (disco de vinil), Fotos (fotos em leque), Monitor de Atividade, Mapas, Lembretes, Ajuda, Dicionário, Podcasts, Acessibilidade, Captura de Imagem/Photo Booth, Utilitário de Sistema, Mail, Pré-Visualização, Utilitário de Disco, Time Machine, QuickTime, Magic Mouse, Mensagens, Gravador de Voz, Catálogo de Fontes e Tempo; as variantes da App Store, do Safari e das Preferências também. A maçã em todos os desenhos de iMac (`computer`, `video-television`, `variety`, `putty`, `xwaylandvideobridge`) vira a marca do mide, no mesmo lugar e tamanho. A lista completa fica no `mide/README.md` do fork.
- **Etapa 3, na sessão:** o `mide-session` cria um perfil do dconf da sessão (`~/.config/mide/dconf/profile`: o banco do usuário, onde tudo continua sendo gravado, e por cima um banco só de leitura que trava só `org.gnome.desktop.interface icon-theme` em `mide`). Assim os apps GTK da sessão do mide usam o tema, e o Cinnamon (ou outra sessão) não muda. `QT_QPA_PLATFORMTHEME=gtk3` faz os apps Qt 5 seguirem o GTK. O mide publica `DCONF_PROFILE` e `QT_QPA_PLATFORMTHEME` para os serviços do D-Bus e reinicia também o portal GTK.

## Correções (2026-10-21, sessão de verdade num Dell Micro 3090)

- **A tela não voltava depois de apagar:** com a tela apagada (DPMS), o desenho do DRM saía cedo sem atender o pedido de quadro (`state.redraw` ficava ligado); o `wake` só avisa quando não há pedido, e sem vblank (monitor desligado) ninguém mais desenhava: mexer no mouse ou no teclado não acendia a tela. Agora o desenho atende o pedido mesmo apagado, e acender (`activity`) acorda o desenho sempre.
- **Depois de suspender:** o aviso de "acordou" do logind (`PrepareForSleep(false)`) refaz as telas (sem quadro pendente, estado do CRTC reavaliado, buffers e cursor de novo), como depois de acender: uma troca de quadro em andamento na hora de suspender podia deixar a tela parada.
- **Botão de ligar:** na sessão, o mide segura o botão no logind (`handle-power-key`); sem isso, fora do GNOME/Cinnamon o logind desligava o computador direto e o trabalho aberto se perdia. Apertar o botão abre a confirmação "Desligar o computador agora?" da barra; com a tela bloqueada, só acende a tela.

## Gravar a tela pelos apps (A19) e atalhos de captura do Mac

- **`wlr-screencopy` v3 no compositor** (`src/compositor/screencopy.rs`): tela inteira e região, `copy` (no próximo quadro) e `copy_with_damage` (quando a tela muda; o primeiro pedido de cada cliente sai logo, para a gravação não começar preta). A imagem sai do quadro que o mide acabou de desenhar (sem desenho extra), convertida para XRGB8888 no buffer de memória compartilhada do cliente. Durante uma gravação que pede o cursor, o DRM desenha o cursor na cena (o plano de hardware não entra na imagem).
- **Portal:** `mide-portals.conf` manda `ScreenCast` e `Screenshot` ao `xdg-desktop-portal-wlr` (OBS, navegador em videochamada); o `mide-update` escreve `~/.config/xdg-desktop-portal-wlr/mide` com a janela de escolha do mide; o `data/mide-check` avisa se o pacote falta.
- **`mide-screencast-picker`:** janela "Compartilhar a tela" com os monitores (o principal já escolhido); o nome do escolhido sai na saída padrão para o portal; Cancelar recusa.
- **⌘⇧4 e ⌘⇧3, como no Mac:** ⌘⇧4 escolhe uma área e, ao soltar o mouse, salva em Imagens/Capturas de tela e copia (sem painel); ⌘⇧3 salva e copia a tela inteira sem abrir nada. Funcionam com o launcher aberto, e a imagem sai com ele. Fora do estilo Mac o ⌘ é a tecla Super; no estilo Mac, a Alt. O app Captura de Tela (Print) continua com o painel e as marcações.

## Foco e escala pedidos pelos apps (A14/A15)

- **`xdg-activation`:** um app pede para trazer uma janela para a frente (link aberto de outro app, notificação clicada, o xwayland-satellite passando o foco de uma janela X11). Pedido recente (até 10 s do token): a janela sobe, volta se estava minimizada e ganha o teclado (`src/compositor/activation.rs`).
- **`wp_fractional_scale`:** cada janela, camada e tela de bloqueio recebe a escala exata da tela onde está (1,25, 1,5...), atualizada a cada quadro só quando muda; apps GTK 4, Qt 6, Firefox e Chromium desenham nítidos em vez de esticados. (O `wp_viewporter`, que eles usam junto, já existia.)

## Transparência de janelas inteiras (A11)

- `[opacity]` no config: `inactive` (janelas sem foco, de 1 = opacas até 0,2) e a opacidade por `app_id` (`"mide-terminal" = 0.95`; multiplica a de sem foco). A janela inteira fica translúcida: conteúdo, barra de título, título, botões e contorno; a sombra fica mais leve na mesma proporção.
- O foco considerado é o do teclado (o estado "ativo" do xdg só muda quando o app confirma, e os apps do kit só confirmam quando redesenham).
- Configurações → Efeitos → Transparência: "Janelas sem foco" (0 a 60%).

## Layer-shell completo (A10)

- **Popups de camadas** (o menu de um ícone da Waybar e de outros painéis): pelo protocolo, o popup nasce sem pai e a camada o adota depois (`get_popup`). O mide espera a adoção, ajusta a posição à tela da camada, registra o popup e manda a configuração; os popups são desenhados na frente da camada, recebem o ponteiro e fecham ao clicar fora (junto com os das janelas).
- Exemplo de teste `examples/mide-layer-popup-teste.rs`: uma camada no topo (azul) com um popup laranja adotado por ela.

## Tray: ícones de apps na barra (B3)

- `src/shell/tray.rs`: a barra é o registro `org.kde.StatusNotifierWatcher` (no barramento da sessão; com outro painel já atendendo, fica sem tray). Cada app que registra um ícone (`StatusNotifierItem`, pelo nome no barramento ou só pelo objeto, como o Ayatana) tem as propriedades lidas numa thread: título, estado (os "passivos" não aparecem), ícone pelo nome (pasta do app, depois o tema) ou a imagem mandada (ARGB32), e o menu. Sinais `NewIcon`/`NewStatus`/... releem o ícone; o app que sai do barramento perde os ícones.
- Na barra: os ícones ficam à esquerda dos do sistema (como no macOS); clique esquerdo chama `Activate` (os apps que só têm menu abrem o menu); clique direito abre o menu do app (`dbusmenu`, o mesmo leitor do menu global), com o título dele no topo; o item clicado chega ao app.
- Exemplo de teste `examples/mide-tray-teste.rs` (ícone laranja, menu "Abrir"/"Sair", tempo de vida `TRAY_TESTE_SEGUNDOS`).

## Menu global dos apps GTK e Qt no Wayland (B2)

- **GTK (`gtk_shell1`)** (`src/compositor/app_menus.rs`): o mide anuncia o `gtk_shell1` com a capacidade de menu global; o app GTK diz onde está a barra de menus dele no D-Bus (`set_dbus_properties`) e deixa de desenhar a barra dentro da janela. A barra do mide pergunta ao compositor (`appmenu`) e lê os menus pelo `org.gtk.Menus` (`src/shell/gmenu.rs`: seções viram separadores, submenus, atalhos `<Primary>s` → `Ctrl+S`), com o estado das ações pelo `org.gtk.Actions` (desligadas em cinza, opções marcadas com ✓). O item clicado manda `Activate` ao app (`app.` no objeto do app, `win.` no da janela). O menu é relido ao abrir.
- **Qt (`org_kde_kwin_appmenu`)**: o app diz o serviço e o objeto do `dbusmenu`; a barra usa o mesmo leitor do menu global do X11 (depende do tema de plataforma do Qt publicar o menu).
- O registrar (`com.canonical.AppMenu.Registrar`) continua tendo preferência; o caminho pelo compositor entra quando o app não registrou nada nele.
- App de teste `tests/apps/gtk-menu-teste.py` (GTK 3: Arquivo/Exibir/Ajuda, uma seção e uma opção marcável).

## Tema escuro (D1, B7, B17)

- **Configurações → Aparência:** Claro ou Escuro (`[appearance] theme = "dark"` no `config.toml`).
- **mide-ui:** `Theme::dark()` e `Theme::system()`; as janelas seguem o tema do sistema e trocam na hora (verificado uma vez por segundo, o arquivo só é relido quando muda). Os componentes não têm mais cores fixas: trilhos, bordas de campos, listras, barras de rolagem, menus e ações destrutivas vêm do tema (`ink`/`shade`, `menu`, `danger`, `sidebar_glass`). A tela de bloqueio fica sempre clara (sobre o papel de parede); apps com tema próprio (`Window::theme`) não mudam.
- **Compositor:** barras de título grafite com título claro no tema escuro.
- **Barra superior:** barra escura com texto branco; menus, painéis (calendário, som, Wi-Fi, Bluetooth, central de controle, confirmações) com a paleta escura. Notificações e "Sobre este computador" também.
- **Apps GTK e Qt (só na sessão do mide):** o mide escreve `color-scheme` e `gtk-theme` (`Adwaita-dark`) no banco do dconf da sessão (`src/platform/appearance.rs`; o mesmo perfil do tema de ícones, agora criado sempre que o dconf existe) e reinicia o portal do GTK; valem para os apps abertos depois da troca. Outras sessões não mudam.

## mide-ui: teclas mortas, listas longas e redesenho parcial (D1)

- Teclas mortas e composição (´ + a = á, ~ + o = õ) conferidas nos apps do mide-ui, também com o idioma "C" (sessão iniciada do console).
- Listas e grades longas: além de ladrilhos e linhas de arquivos, as linhas de lista (`list_item`) e os interruptores (`switch_detail`) fora da área à vista só ocupam o lugar e recebem o clique, sem desenhar.
- Redesenho parcial: cada quadro manda ao compositor só o retângulo que mudou desde o anterior (`damage_buffer` da área diferente); digitar num campo não reenvia a janela inteira.

## Diálogos e seletor de arquivos do mide-ui (D1) e "Abrir…" no Editor de Texto (E2)

- `ui.alert(título, texto, botões)`: aviso pronto por cima da janela; devolve o botão clicado (o último é o principal; Esc = primeiro, Enter = último). Painéis de diálogo seguem o tema (escuros no tema escuro).
- `ui.scroll_area(altura, ...)`: área de altura fixa que rola (a `page` agora usa a mesma base), com a barra de rolagem no tom do tema.
- `FileChooser` (`src/kit/chooser.rs`): Abrir, Salvar e Escolher pasta. Lugares (pasta pessoal, Área de trabalho, Documentos, Downloads, Imagens), pasta de cima, caminho com `~` (cortado pelo começo quando é longo), lista com pastas primeiro e tamanhos, duplo clique entra na pasta ou escolhe, Enter confirma, Esc cancela, filtro por extensões, ocultos escondidos; no modo Salvar, campo do nome com foco, clicar num arquivo usa o nome dele, nome com "/" é recusado e um arquivo que já existe pede "Substituir?".
- Editor de Texto: botão "Abrir…", Ctrl+O e menus do app na barra (Arquivo: Nova janela, Abrir…, Salvar, Salvar como…; Editar: Buscar e substituir…). Abrir num editor sem título e vazio carrega nele; com um documento aberto, abre outra janela. "Salvar como…" usa o seletor (começa na pasta do arquivo, ou em Documentos).

## mide-ui nítido em telas com escala (D1, A15)

- Os apps do mide-ui desenham na resolução real da tela: a janela pede a escala exata ao compositor (`wp_fractional_scale`, 1,25 = 150/120), desenha a imagem em pixels (tamanho em pontos × escala) e diz o tamanho em pontos pelo `wp_viewporter`. Sem a escala fracionária, usa a escala inteira da tela (`set_buffer_scale`).
- O layout continua em pontos: `mide::ui::draw` tem a escala da thread (`scale`, `tf`, `px`) e as funções de desenho (formas, sombras, vidro, colar ícones e áreas) e o texto convertem pontos em pixels; os ícones são carregados no tamanho em pixels; miniaturas do app são ampliadas (`blit_image`). Cliques e o vidro continuam em pontos.
- O Terminal e a Captura de Tela pintam pixels por conta própria e ficam em escala 1 por enquanto (`Window::fixed_scale`); a tela de bloqueio também (as outras telas copiam a imagem dela).
- Compositor: os shaders das decorações (botões da barra de título, contornos, cantos, vidro das prévias, sombras) recebiam o raio em pixels com o tamanho em pontos; com escala 2 os botões viravam losangos. Agora tudo em pontos.

## Configurações → Teclado: layout (B7)

- Lista "Layout" (o do sistema, ABNT2, EUA, EUA internacional com acentos, EUA AltGr, Reino Unido, Portugal, Espanha, América Latina, França, Alemanha, Itália), gravada em `[keyboard] layout`/`variant`; o compositor troca o mapa de teclas na hora (`reload`), sem reiniciar, e usa o mesmo ao iniciar. Vazio = `/etc/default/keyboard`.
- Listas suspensas do mide-ui ficam da largura do nome mais longo (antes cortavam em 220 px).

## Configurações: Idioma e região, Energia e Apps padrão (B7)

- **Idioma e região:** "Idioma" e "Formatos (data, hora, números e moeda)" entre os idiomas instalados que a lista sabe nomear (`locale -a`), gravados em `[locale] lang`/`formats`; o `mide-session` exporta `LANG`/`LANGUAGE` e `LC_TIME`, `LC_NUMERIC`, `LC_MONETARY`, `LC_PAPER`, `LC_MEASUREMENT` no próximo login, e a sessão passa os mesmos aos serviços do D-Bus.
- **Energia:** "Suspender o computador após" (nunca, 15/30 min, 1/2/3 h; `[power] suspend_minutes`), contado como o bloqueio (não suspende enquanto um app pede a tela acesa) e uma vez por período sem uso; "Botão de ligar" (perguntar, suspender, desligar, nada; `[power] button`).
- **Suspender, reiniciar, desligar e bloquear pelo logind no D-Bus** (`org.freedesktop.login1`): funciona com o systemd e com o elogind (Slackware, Void, Gentoo sem systemd); sem resposta, cai no `systemctl`/`loginctl`.
- **Apps padrão:** Navegador, E-mail, Pastas, Textos, Imagens, Vídeos, Músicas e PDF; a lista vem dos apps que declaram o tipo (`MimeType`) e a escolha vai para `~/.config/mimeapps.list` (`[Default Applications]`, mantendo o resto do arquivo), o mesmo do `gio open`, `xdg-open`, GNOME e Cinnamon (`src/applications/default_apps.rs`). O mide respeita a escolha: com outro app padrão para pastas ou textos, eles não abrem mais no Arquivos/Editor do mide.
- **Barra lateral do mide-ui rola** com a roda do mouse quando os itens não cabem, e abre mostrando o item escolhido.

## Arquivos: seleção múltipla, arrastar e soltar e "Abrir com…" (B8)

- **Seleção múltipla:** Ctrl+clique junta ou tira, Shift+clique escolhe do item principal até o clicado (na ordem da tela, na grade e na lista), Ctrl+A escolhe tudo. Delete, "Mover para a Lixeira", Copiar/Ctrl+C + Colar, Duplicar e Compactar valem para todos (vários itens viram "Arquivo.zip", como no Finder); o menu mostra "N itens" e esconde o que só faz sentido para um (Renomear, Copiar caminho, Abrir no Terminal). Botão direito num item de fora da seleção escolhe só ele.
- **Arrastar e soltar:** apertar num item e andar mais de 6 pontos arrasta a seleção (ou só ele); o nome (ou "N itens") segue o ponteiro numa etiqueta azul e a pasta de destino ganha contorno; soltar move para a pasta (com Ctrl, copia), também entre discos (`files::move_into`: troca de nome, ou copia e apaga). Mensagem "N itens movido(s) para …".
- **"Abrir com…":** no menu de um arquivo, abre a lista dos apps que abrem o tipo dele (tipo pelo shared-mime-info, `default_apps::mime_for`; o padrão primeiro, marcado "padrão"); clicar abre o arquivo no app (`apps::open_with`). Os apps são carregados numa thread ao abrir o Arquivos.
- **mide-ui:** `ui.pointer()` e `ui.over(rect)` públicos (achar onde soltar algo arrastado).

## Movimento num lugar só e o azul único (B17)

- `src/shell/motion.rs` (`mide::motion`): todas as durações da tabela do `docs/design.md` (menus 120 ms, prévias 160, fechar 180, dock 200/450, lista do Arquivos 180+25, troca de visão 200, vidro 220, mover janela 220, pasta do launcher 240, launcher 260/170, página 320, pasta nova 340, papel de parede 450, lâmpada 650) e as curvas (`ease_out` cúbica, `ease_out_soft`, `smooth`, `ease_in_out`, `ease_out_back`, `progress`). O compositor (`state.rs`, `genie.rs`, `wallpaper.rs`, `preview.rs`), a barra, a dock, o launcher, o Arquivos e os menus do mide-ui usam daqui.
- Azul de destaque único: a barra superior (menus, painéis, calendário, controles, confirmações) e os menus da dock usam a cor de destaque do tema do mide-ui (`[10, 110, 235]`; no escuro, `[30, 125, 245]`), em vez de três azuis diferentes; os menus da dock também seguem o tema escuro.

## Tema de ícones: tipos de arquivo e símbolos (B15, etapa 4)

- Revisados os 298 tipos de arquivo e 565 símbolos monocromáticos do fork com folhas de contato (`examples/mide-folha-de-icones`: desenha uma grade de SVG/PNG com o carregador do mide, que abre os SVGs do WhiteSur que o ImageMagick não abre).
- No fork (`mide/apply.py`, etapas 5 e 6; commit `11f8484`): a caixa marrom com fita do instalador de pacotes virou caixa verde-azulada lisa (pacotes, executáveis, componentes do sistema e o compactador); Apple Music, Xcode, rosto do Finder, bússola do Safari, "A" da App Store e das pastas de modelos e o pássaro do Swift deram lugar a desenhos do próprio tema (ou à sacola com seta). Ícones de apps de terceiros que usam caixas como marca ficaram.
- `data/icons.version` aponta para a versão nova (o `mide-update` instala).
- `data/mide-check`: avisa quando falta o plugin do GTK para Qt 5 ou Qt 6 (`qt5-gtk-platformtheme`, `qt6-gtk-platformtheme`); recomendados na instalação.

## Espelhar telas (A15)

- `[monitors] mirror = true` (Configurações → Monitores → "Espelhar telas", no fim da página, vale na hora): todas as telas ficam em (0, 0); as que não são a principal ganham a escala que deixa a largura lógica igual à da principal (uma tela de 1920 espelhando uma de 1366 fica em 1,41, nítida), e ao desligar voltam à escala das Configurações.
- As telas espelhadas desenham a barra, a dock, a área de trabalho e as prévias da principal (`State::layer_output`); o ponteiro e os cliques nas camadas usam a principal (`output_at`).

## Vários layouts de teclado e o seletor na barra (B18), grupos de atalhos que recolhem (B19)

- Configurações → Teclado: a lista dos layouts escolhidos (sem nenhum, aparece o do sistema), "Remover" em cada um (com mais de um) e "Adicionar layout" (o primeiro acréscimo mantém o do sistema na frente). Grava `[keyboard] layouts = "br,us:intl"` (`mide::keyboard_layouts`; o formato antigo de um layout só continua valendo).
- Compositor: o mapa de teclas tem um grupo por layout; a ação `next_layout` (Ctrl+Super+Espaço; no estilo Mac, Ctrl+⌥+Espaço, como no macOS) passa ao próximo; o canal de controle tem `layout` (o ativo) e `layout N` (trocar).
- Barra superior: com mais de um layout, a sigla do atual ("BR", "US", "US-I") num contorno, à esquerda do relógio; o clique abre a lista com o ativo marcado e "Configurações de teclado…". Interruptor "Mostrar o layout na barra superior" em Teclado (`[keyboard] show_layout`).
- Os grupos da lista de atalhos (Janelas, Launcher e busca, Apps, Sistema) recolhem e expandem pelo título, com a setinha e o número de atalhos (`ui.disclosure`, componente novo do mide-ui); o estado fica em `[settings] shortcuts_closed`; buscando, os grupos com resultado ficam abertos.
- Corrigido: "Configurações de bateria…" abria o Wi-Fi (agora abre Energia).

## Animações que faltavam (A20)

- **Fechar janela suave em todos os casos:** o compositor guarda uma foto recente de cada janela (tirada no quadro depois de um commit do app, no máximo a cada 300 ms quando ele muda sem parar). Quando o app fecha sozinho (atalho do próprio app, botão desenhado por ele, processo que termina), essa foto encolhe e esmaece, como já acontecia quando o mide pedia o fechamento.
- **Ícone pulando na dock:** ao abrir um app pela dock (com as animações ligadas e o app ainda sem janela), o ícone pula acima da dock, como no Mac, numa camada própria e transparente (`mide-dock-pulo`, mesma largura e margem da dock, sem receber cliques), até a janela aparecer (termina num pouso; no máximo 10 s). O lugar dele na dock fica vazio enquanto pula.
- **Arquivos, lista:** abrir e fechar pastas virou uma sanfona: as linhas de dentro entram (ou saem) uma a uma, com um espaço que cresce, e as de baixo deslizam junto; ao fechar, a pasta só fecha de verdade no fim. A duração acompanha o número de itens (180 a 400 ms, com a curva de entrada do `mide::motion`).

## Gravar a tela em vídeo com áudio (A21)

- **⌘⇧5** (`super+shift+5`; no estilo Mac, ⌘ é o Alt): a Captura de Tela abre no modo gravar, com um painel embaixo: **Tela inteira** ou **Área** (arrastar para escolher), **Som do sistema** e **Microfone** (lembrados em `[record]`), Cancelar e **Gravar** (ou Enter). Com uma gravação em andamento, ⌘⇧5 para.
- **Compositor** (`src/compositor/record.rs`, comandos `record start [full|x y w h] [sistema] [microfone]`, `record stop`, `record status`): depois de desenhar a tela, copia a área gravada (em pixels, com lados pares) e manda ao `ffmpeg` pela entrada, com a hora de chegada de cada quadro; com a tela parada, uma linha de execução repete o último quadro a cada 100 ms (o vídeo acompanha o tempo e o som). O cursor entra na imagem. Os primeiros 250 ms ficam de fora (o painel ainda sumindo). Fila curta: se o `ffmpeg` atrasar, quadros são pulados, sem travar o desenho.
- **ffmpeg** (dependência obrigatória): H.264 (`libx264`, `veryfast`, CRF 23, 30 quadros por segundo) e AAC; som do sistema pelo monitor da saída padrão (`@DEFAULT_MONITOR@`) e microfone pela entrada padrão (`@DEFAULT_SOURCE@`), misturados quando os dois; arquivo `Vídeos/Gravações de tela/Gravação de tela AAAA-MM-DD HH-MM-SS.mp4`. Sem o ffmpeg, o aviso diz como instalar.
- **Barra superior:** enquanto grava, o botão de parar (quadrado num círculo) com o tempo (00:12); o clique para. No fim, notificação "Gravação salva" com o caminho.
- `places::videos_dir` (pasta de vídeos do usuário, `XDG_VIDEOS_DIR`).

## Sons do sistema (A22)

- **Sons do mide, feitos do zero** (`src/platform/sounds.rs`): sintetizados por código (senos com harmônico leve e queda exponencial, ruído filtrado com envelope), sem arquivo de som de terceiros: notificação (duas notas subindo), obturador (dois estalos), Lixeira (papel amassado), volume (toque curto), bateria fraca (notas descendo), pronto (três notas subindo), entrada na sessão (acorde aberto), aparelho conectado/desconectado e o alerta escolhido (Vidro, Gota, Sino ou Pop).
- **Tema de sons do freedesktop `mide`:** na primeira vez, vira `~/.local/share/sounds/mide` (WAV estéreo de 48 kHz, nomes da especificação: `message-new-instant`, `screen-capture`, `trash-empty`, `bell`, `dialog-warning`...), refeito quando os sons ou o alerta mudam. Na sessão do mide, o banco do dconf põe `org.gnome.desktop.sound theme-name='mide'` e `event-sounds` (apps GTK com libcanberra tocam os sons do mide).
- **Onde tocam:** notificação chegando (não no Não perturbe, nem se o app pede silêncio ou manda o próprio som); captura de tela (uma vez por captura); esvaziar a Lixeira (Arquivos e dock); ao soltar o volume na barra; sino do terminal com o sino visual desligado; bateria passando de 10%, descarregando (com um aviso); gravação de tela salva; entrada na sessão.
- **Tocar:** `pw-play` (PipeWire), ou `paplay`, no volume dos efeitos; nos testes (`MIDE_SYSTEM_DRY_RUN`), só "som (teste): nome" no log.
- **Configurações → Som → Efeitos sonoros:** "Tocar efeitos sonoros" (`[sounds] enabled`), "Volume dos efeitos" (`volume`, 70 por padrão; toca ao soltar) e "Som de alerta" (`alert`; toca a prévia ao escolher).

## Calculadora completa, etapa 1 (E3b)

- **Motor de contas próprio** (`src/calculator/`, sem crates de terceiros, com testes sem tela): o app só desenha as teclas e chama `mide::calculator`.
  - **Básico e Científico** (`engine.rs`): precedência (2 + 3 × 4 = 14) e parênteses (uma pilha por nível; "=" fecha os que ficaram abertos), multiplicação implícita antes do "(" (2 (3 + 4) = 14), "=" repetido (também depois de fechar parênteses: 2 × (3 + 4 = = repete × 7), troca de operação refazendo a precedência (2 − 3 × trocado por + dá 2 − 3 + 4), ± logo depois de uma operação começa um número negativo (5 × ± 3 = −15), % (100 + 10% = 110), C e AC.
  - **Precisão:** o número da tela é "digitado" (texto) ou "valor" (o `f64` inteiro); as contas seguintes não partem do número cortado em 12 algarismos (1 ÷ 3 = × 3 = dá 1). Somas e subtrações que deveriam dar zero e sobram 1 ou 2 algarismos de arredondamento viram zero (0,1 + 0,2 − 0,3 = 0).
  - **Funções do Científico:** x², x³, xʸ, eˣ, 10ˣ, 2ˣ, 1/x, √, ∛, ʸ√x (raiz ímpar de negativo dá o valor real), ln, log₁₀, log₂, logᵧ, x! (inteiros multiplicando; os outros pela função gama, até 170,5!), sen/cos/tg e as inversas, hiperbólicas e inversas, π, e, EE, Rand, Rad/Grau e a tecla 2nd. Em graus, o ângulo é reduzido a uma volta e os múltiplos de 90° saem exatos (sen 1800° = 0, tg 90° = Erro); em radianos, o resto do arredondamento de π vira 0 (sen π = 0) sem zerar ângulos minúsculos.
  - **Memória** (mc, m+, m−, mr), a mesma no RPN; m+ e m− fecham o número da tela.
  - **Histórico:** cada conta com a expressão ("2 + 3 × 4", "√(9)", "(3 + 4)") e o resultado; também as do RPN ("9 + 1"); até 500 contas.
  - **Programador** (`programmer.rs`): inteiros de 64 bits com sinal (complemento de dois) em HEX, DEC, OCT e BIN; AND, OR, XOR, NOR, X<<Y, X>>Y, <<, >> (aritmético, como ÷ e mod com sinal: −8 >> 1 = −4), RoL, RoR, byte⇄, ~ e ±; precedência como em C; troca de operação; "=" repetido; ± durante a digitação (−5 seguido de 3 é −53); i64::MIN ÷ −1 dá a volta (só ÷ 0 é erro); bits clicáveis; o caractere Unicode do número ("A", "ê", "😀"); colar na base da tela ("FF" em HEX, "0x1F", "0b101").
  - **RPN** (`rpn.rs`), como as calculadoras RPN clássicas: pilha X/Y/Z/T, Enter duplica X e desliga a subida da pilha; constantes, mr e números colados sobem a pilha; x↔y e R↓ religam a subida; ± durante a digitação troca o sinal (5 ± 3 = −53); EE faz parte da digitação (2 EE 3 = 2.000; ± depois do EE troca o sinal do expoente); % é Y × X ÷ 100; ⌫ fora da digitação apaga X; C apaga X e um segundo C seguido apaga a pilha ("AC"); uma conta com erro não mexe na pilha e a tecla seguinte só apaga o aviso.
  - **Números na tela** (`format.rs`): vírgula decimal, ponto de milhar, no máximo 12 algarismos (o arredondamento nunca passa disso), notação científica com os algarismos que cabem (2⁵⁰ = 1,125899907e15) e de 0,000001 para baixo; casas decimais fixas (empates arredondam para longe do zero, como numa calculadora); colar entende "1.234,5", "1.234", "1.234.567", "1234.5", "1,234.5" e "−3".
- **App** (`mide-calculator`): Visualizar → Básica, Científica e Programador (Ctrl+1/2/3; a janela muda de tamanho e já abre no tamanho do modo lembrado), "Notação polonesa reversa (RPN)", "Mostrar o histórico" (Ctrl+T, painel à direita que rola com a roda do mouse; clicar numa conta traz o valor exato), "Separador de milhar" e "Casas decimais" (Automático, 0–4, 6, 8, 10, 15); Editar → Desfazer (Ctrl+Z) e Refazer (Ctrl+Shift+Z) das contas, Copiar (sem os pontos de milhar, para colar em qualquer lugar), Colar, Copiar o histórico e Limpar o histórico. O número da tela passa de um modo para o outro (também ao ligar e desligar o RPN). Teclado e teclado numérico na ordem em que as teclas foram apertadas; no RPN, Tab e ( são x↔y e ) é R↓; no Programador, A–F, & | ^ ~ % < >. Opções em `[calculator]` (`mode`, `rpn`, `history`, `radians`, `decimals`, `thousands`).
- **Completude da etapa 1** (itens apontados pelo crítico da revisão): histórico também no Programador ("0xFF AND 0xF = 0xF", clicar traz o inteiro exato de 64 bits); 2nd troca eˣ por yˣ (3 yˣ 2 = 8); RPN com R↑ e LASTx (no Científico, 2nd nas teclas da pilha; no Básico, uma fileira a mais com x↔y, R↓, R↑ e LASTx, e a janela cresce essa altura); EE dentro do número digitado também fora do RPN (2 EE 3 mostra "2e3"; ± depois do EE troca o sinal do expoente; o expoente tem até 3 algarismos); a conta em andamento em letra pequena acima do número ("2 × (3 +"; depois do "=", a conta feita); ⌫ na tela enquanto um número é digitado (mouse e toque); base do Programador lembrada (`[calculator] base`); clique direito numa conta do histórico copia a conta ou só o resultado; atalhos F9 (±), Ctrl+R (RPN) e, no Científico, letras para as funções (s, c, t, n, l, r, q, p, e, !).
- **mide-ui:** `Ui::request_size(tamanho, mínimo)` (o app pede outro tamanho de janela; o quadro já sai no tamanho novo). O Delete do teclado numérico (NumLock desligado) vale como Delete em todos os apps. O tamanho do compositor vale sempre com a janela maximizada, em tela cheia ou lado a lado; solta, um `configure` repetido com o mesmo tamanho (o mide reenvia o estado a cada troca de foco) não desfaz o tamanho pedido pelo app, e um pedido feito com a janela presa vale quando ela fica solta.
- **Testes:** o roteiro do autoteste digita "+", "*" e "/" pelo teclado numérico (iguais em qualquer layout; no ABNT2 a tecla do "/" americano dá ";").
- Fica para a etapa 2: conversões de unidades e de moeda e o Math Notes (contas digitadas em texto).

## Calculadora, etapa 2: conversor de unidades (E3b, partes 1 a 3 do plano da etapa 2)

- **Motor de unidades** (`src/calculator/units.rs`, sem tela e sem crates): 15 categorias e 140 unidades — Comprimento, Área, Volume, Massa, Temperatura, Tempo, Velocidade, Energia, Potência, Pressão, Força, Ângulo, Dados, Transferência de dados e Consumo de combustível —, com as de costume brasileiro (alqueires paulista e mineiro, arroba de 15 kg, xícara de 240 mL, colheres, cv, BTU/h, TR, mca, kgf/cm², mmHg, psi). Os fatores saem de poucas definições oficiais (polegada 0,0254 m e libra 0,45359237 kg de 1959, gₙ, galão de 231 pol³, galão imperial, caloria termoquímica de 4,184 J e a internacional de 4,1868 J no BTU, au, parsec, ano-luz juliano); nenhum número final é digitado, e um teste confere 22 fatores contra a tabela B.8 do NIST. Temperatura afim; L/100 km recíproco (0 não tem conversão); ano de 365 dias.
- Também no motor: a busca do seletor (sem acento nem maiúscula; símbolo igual, começo do nome, o resto; "peso" acha a Massa), o reconhecimento de unidades num texto para o futuro Math Notes (`lookup` e `longest_at`: m e M, b e B, min e mi; "km/h em m/s" acha km/h; o "a" do are só depois de um número) e os pares lembrados por categoria (`Pairs`: "temperatura=f>c;comprimento=pol>cm", do mais recente ao mais antigo).
- **Conversor na Calculadora** (`src/bin/mide-calculator/`, agora uma pasta, com `converter.rs`): Visualizar → "Conversor de unidades" (Ctrl+U), na Básica e na Científica; a janela cresce 64 pt (Básica 250×444) e as teclas descem. O visor vira duas linhas — a ativa (o número da tela, branca, até 40 pt) e a outra (a conversão a cada tecla, cinza) —, com o nome da unidade e ⌄ à esquerda (o símbolo, se o nome não cabe), o ⇅ e a categoria entre elas.
  - Usar a conversão: clique na outra linha, ↑/↓ ou Converter → "Usar a outra linha". Vale como uma tecla de função: no meio da conta vira o operando ("2 + (12,5 pol → cm) = 33,75" no histórico); no RPN troca o X (o LASTx guarda o anterior) e entra no histórico na hora.
  - ⇅ ou Ctrl+Shift+U trocam as unidades de linha (o número fica: "100 °F = 37,7777777778 °C" vira "100 °C = 212 °F").
  - Escolher a unidade: clique no nome, Ctrl+L ou Converter → "Escolher a unidade…" abrem o seletor; mesma categoria muda só a linha (a unidade da outra linha troca as duas); outra categoria leva o par lembrado dela (ou o padrão).
  - Menu Converter (só com o conversor à vista): Recentes (até 5 pares) e Categoria; Editar → "Copiar a conversão" ("12,5 pol = 31,75 cm"); clique direito numa linha: copiar o número, a conversão, escolher a unidade, trocar.
  - Desfazer e refazer cobrem as trocas de unidade e o uso da outra linha. No Programador o conversor some e volta igual. Opções em `[calculator]` (`convert`, `convert_pairs`).
  - O log registra "calculadora: conversão 100 °F = 37,7777777778 °C" (a bateria confere por ele).
- **mide-ui:** seletor de lista com busca (`ListPicker`, `src/kit/picker.rs`): grupos (as categorias, em ordem alfabética), "‹ Todos os grupos", busca sem acento, ↑/↓ pulando itens desativados, Enter, Esc e "Cancelar"; a lista volta ao topo quando a busca muda e rola até o item marcado. Na busca, o Enter escolhe o melhor resultado, mesmo que a unidade atual também apareça ("metro" acha os Centímetros, mas escolhe os Metros); o clique que abriu o seletor não escolhe nada nele, e depois de trocar de grupo os itens esperam o intervalo do duplo clique. Componentes novos: `ui.choice_item` (item com a pílula azul do marcado) e `ui.scroll_area_showing` (rola até uma faixa). `ui.alert` cabe em janelas estreitas (os botões encolhem ou ficam um embaixo do outro).

## Calculadora, etapa 2: Notas matemáticas (E3b, partes 7 a 10 do plano da etapa 2)

- **Motor das notas** (`src/calculator/notes/`, sem tela e sem crates): texto livre em que a linha que termina em "=" mostra o resultado depois dele. Léxico próprio (números em português e em inglês, com ponto de milhar, vírgula decimal, expoente e fração colada; palavras com acento; "47x96" e "1h30min" separados; símbolos de moeda), parser Pratt com a precedência da calculadora e multiplicação implícita, e avaliador com as mesmas contas do teclado (`Binary::apply`, `Unary::apply`, o fatorial). Variáveis ("aluguel = 1.200", sem diferença de maiúscula e acento), funções em português e em inglês (sen, cos, raiz, ln, arred, mín, máx, mod...), porcentagem ("100 + 10% =" dá 110), graus e radianos como no teclado, prosa antes da conta ("Hoje gastei 2 × 3 =" dá 6), "x" como vezes entre números e "e" como conjunção quando é prosa. Erros com o trecho a sublinhar e mensagem em português ("“y” não é uma variável nem uma unidade", "“x” é definida mais abaixo (linha 2): defina antes de usar", "Divisão por zero"...). Resultado só no "=" do fim da linha; uma resposta já escrita ("2 + 2 = 4") não mostra nada. Bancada: 500 linhas em ~1 ms, 5.000 em ~9 ms.
- Revisão do motor (dois revisores e um corretor): 13 achados corrigidos, cada um com teste de regressão (nome desconhecido antes de + ou −, variável definida mais abaixo, função sem fechar, "e" depois de prosa, linha comprida O(n²), pilha funda...). O fatorial do teclado também passou a dar infinito (tela "Erro") acima de 171,7, em vez de NaN.
- **Gravação** (`src/calculator/notes/store.rs`): uma nota por arquivo de texto em `~/.local/share/mide/calculadora/notas` ("20261022-153012.txt"), só com o que foi digitado (os resultados são recalculados ao abrir). A gravação segura saiu do Editor de Texto para `mide::files::write_atomic` e vale para os dois; com a revisão, ela segue links simbólicos (um `~/.bashrc` que aponta para um repositório de configurações continua link e o arquivo de verdade recebe o texto), o temporário tem nome único, nasce com as permissões do original e sem seguir nem truncar nada que já exista, e é apagado se a gravação falha.
- **mide-ui:** `ui.text_area_with(doc, altura, TextAreaLook { .. })`: sem números de linha, fonte proporcional, outro tamanho, dica com o documento vazio (cortada com "…") e decorações (`Decorations`: trechos coloridos, sublinhado pontilhado dos erros e texto depois do fim de uma linha), pedidas a cada quadro já com a tecla do quadro. Com o cursor no fim de uma linha que tem texto depois do fim, a área rola para ele ficar à vista; nas outras linhas, o que não cabe termina com "…". Tabulações em trechos coloridos ficam no lugar certo. A resposta traz a posição do texto sob o ponteiro no quadro de um clique. `TextDoc::can_undo`/`can_redo` para o menu Editar. O `text_area` do Editor de Texto é o mesmo componente com a aparência e as teclas de antes.
- **Modo Notas na Calculadora** (Ctrl+4 e Visualizar → "Notas matemáticas", janela 720×480): lista das notas à esquerda (Ctrl+T, lembrada), barra com o título, "Nova nota" e "Mover para a Lixeira", a nota em letra de 15 pt e a linha de estado com o erro da linha do cursor (em vermelho) e Graus/Radianos. O resultado aparece em azul depois do "=", as variáveis num tom entre o azul e o texto, os erros com pontilhado vermelho. Segue o tema claro ou escuro, as casas decimais e o separador de milhar do Visualizar.
  - Grava 1 s depois da última tecla numa thread à parte (o disco lento não trava a janela), e na hora ao trocar de nota ou de modo e ao fechar; a nota editada sobe na lista e o título é a primeira linha; uma nota nova vazia não vira arquivo; a última nota aberta fica lembrada (`nota` em `[calculator]`).
  - Menus: Arquivo (Nova nota, Exportar com os resultados…, Mover a nota para a Lixeira) e Editar (Desfazer e Refazer da nota, Cortar, Copiar, Colar, Selecionar tudo, Copiar o resultado da linha, Copiar a nota com os resultados); no Visualizar, RPN e conversor ficam desativados e "Mostrar o histórico" vira "Mostrar a lista de notas". Novo em todos os modos: Visualizar → "Ângulos em radianos".
  - Clique direito num resultado: copiar o resultado, copiar só o número ou "Levar para a calculadora" (volta ao último modo de teclado com o número na tela).
  - Mover para a Lixeira abre a nota de baixo (ou uma nova); a nota vai para a Lixeira do sistema (dá para recuperar pelo Arquivos).
  - O log registra o que muda em cada linha ("calculadora: notas: linha 1 = 360", "...linha 4: erro: ..."), as gravações, as cópias e a Lixeira (a bateria confere por ele).
- Revisão da área de texto e do modo Notas (quatro revisores, um verificador por achado e um crítico de completude): 24 achados corrigidos, entre eles o custo de medir a posição do ponteiro a cada movimento do mouse (agora só no clique), o resultado cortado na borda, as tabulações, o Enter do "Exportar" que entrava na nota, o foco perdido ao mostrar a lista e o `fsync` dentro do quadro.
- Conferência das correções (três verificadores, um por frente, e um crítico): mais 19 ajustes. Nas notas: fechar a janela com uma nota que não gravou mostra um aviso (Cancelar, Fechar sem gravar, Tentar de novo) e o Exportar que falha também avisa; duas Calculadoras na mesma nota não se apagam (o texto daqui vira uma nota nova se o arquivo mudou fora); uma nota que não é UTF-8 abre só para ler e nunca é gravada; a Lixeira leva o que foi digitado por último; os botões da barra e a lista devolvem o foco à nota; ir do Programador às Notas e voltar não muda o número. No mide-ui: a posição do clique numa linha longa passou a ser achada por busca binária (um JSON minificado não trava mais o Editor de Texto ao clicar), o título encolhe com "…" dentro de `sized`, a roda não rola a lista atrás de um diálogo e o Enter confirma o "Substituir?" do seletor de arquivos. Na gravação segura: só segue links que o kernel também seguiria (um link plantado por outro usuário em `/tmp` dá erro de permissão), o grupo e o setuid do original continuam, e nomes longos não fazem o temporário passar do limite.
- Fica para a parte 11: unidades e moedas dentro das notas ("10 km em milhas =", "R$ 1.200 + 300 =").

## Janela restaurada que ignorava cliques e teclas (A24, bug do VS Code)

- Causa: o mide guarda as janelas minimizadas numa lista e não manda input para as que estão nela (as que estão saindo, na animação). O "minimizar tudo" (Super+D) e o botão de minimizar não conferiam se a janela já estava na lista: uma janela ainda na animação de saída, ou um Super+D repetido, entrava duas vezes. Ao restaurar saía uma entrada e a outra ficava: a janela voltava à tela, mas cliques e teclas eram ignorados (parecia congelada). Maximizar pela barra de título, que é do mide, destravava.
- Correção (`src/compositor/wm.rs`, `src/compositor/input.rs`): uma entrada só por janela, a restauração limpa as que sobraram e o Super+D deixa como estão as janelas que já estão saindo.

## Calculadora, etapa 2: moeda no conversor (E3b, partes 4 e 5 do plano da etapa 2)

- Decisões do usuário (2026-10-22): cotações do Banco Central do Brasil; busca pelo `curl` como programa externo; pergunta na primeira vez; falha de rede avisada ("Houve um problema de rede e não foi possível buscar as cotações agora").
- **Motor das moedas** (`src/calculator/currency.rs`, sem tela e sem crates): 149 moedas que o BC publica, mais o real, em português (nome, plural, símbolo, casas decimais da ISO 4217, apelidos); busca e reconhecimento ("dólares", "US$", "$", "reais", "R$", "₲"); leitura do arquivo "Cotação de todas as moedas" do fechamento PTAX escrita à mão, pela taxa de venda: tipo A = dólar ÷ paridade, tipo B = dólar × paridade, conferida contra a taxa publicada (0,5%); recusa página de erro em HTML, linhas incompletas, datas misturadas, valores não positivos ou infinitos e arquivo sem o dólar; deixa de fora o ouro (vem por grama), o DES e as unidades de conta (CLF, COU, CNH, MRO, SLL).
- **Cotações** (`src/calculator/rates.rs`): data esperada do boletim (dia útil depois das 13h30 de Brasília, em UTC−3 fixo; senão o dia útil anterior); cache em `~/.cache/mide/cotacoes` (`bcb.csv` e `estado.toml`); quando buscar (no máximo uma vez por boletim; sem boletim, de novo em 1 h; sem conexão, em 15 min; feriados lembrados sem pedir de novo); o `curl` com os argumentos em vetor, sem shell, só https, ignorando o `~/.curlrc`, com tempo e tamanho máximos; os códigos de saída viram estados (sem boletim, sem conexão, rede pedindo login, resposta estranha, curl ausente, disco); volta até 5 dias úteis em 404; o arquivo baixado vai para um temporário próprio da busca e só troca o guardado depois de validado. Revisado (8 achados corrigidos, entre eles erro 5xx do BC tratado como feriado e quedas no meio da transferência).
- **Moeda no conversor da Calculadora:** categoria Moeda, a primeira no seletor e no menu Categoria (par inicial USD → BRL, lembrado como "moeda=USD>BRL"); conversão pela cotação, com as casas da moeda quando "Casas decimais" está em Automático (real 2, iene 0). A busca só acontece quando a pessoa usa moeda, numa thread que acorda a janela (a Calculadora não trava); na primeira vez, a pergunta "Buscar cotações?" (Não buscar / Buscar), lembrada em `currency_online`. A faixa do conversor mostra "BCB · 21/10/2026" ou o estado ("Buscando cotações…", "Sem conexão · cotação de 20/10", "Cotação antiga…", "Sem cotações · Tentar de novo", "Instale o curl para buscar cotações"); um clique nela (ou Converter → "Cotações de moedas…") abre a janela com a taxa do par, o interruptor "Buscar na internet", "Atualizar" e o aviso de que a taxa é de referência (bancos cobram outra taxa e o IOF). Uma busca que falha mostra o aviso "Cotações não atualizadas" com a mensagem e a cotação que vale.
- Nos testes nada usa a internet: o `scenario.sh` marca `MIDE_NO_NETWORK=1`, e sem o `curl` falso da bateria a Calculadora não busca.
- `curl` entra no `INSTALATION.md` e no `data/mide-check` (aviso, não obrigatório).
- Ficam para depois: a reserva no Banco Central Europeu (parte 6, opcional) e as moedas e unidades dentro das notas (parte 11).

## Pastas coloridas nas listas da dock (B24)

- Causa: no tema do mide (do WhiteSur), os ícones de 16, 22 e 24 px das pastas (e de outros lugares) são desenhos só de contorno, na cor do texto; a lista de Downloads e da Lixeira pede 24 px e recebia o contorno, que parecia um símbolo ou um tema mal acabado.
- Correção (`src/applications/icons.rs`): para nomes que não são `-symbolic`, a busca no tema usa o desenho grande (48 px ou mais, o colorido) e reduz para o tamanho pedido. Vale em todo lugar que mostra arquivos (dock, Arquivos, busca, área de trabalho, Abrir com…); os ícones `-symbolic` das barras laterais continuam de contorno, como devem.

## Teclas multimídia (A23)

- O compositor trata as teclas XF86 de qualquer teclado (o receptor USB de um teclado sem fio aparece como mais um aparelho do libinput, e as teclas chegam iguais): volume +5% e −5% (`wpctl`, no máximo 100%, com o som de confirmação do volume), mudo, microfone mudo, brilho ±5% (`brightnessctl`, sem chegar a apagar) e tocar/pausar, pausar, parar, próxima e anterior pelo MPRIS no D-Bus (no player que está tocando, ou no primeiro aberto). Volume e brilho valem também com a tela bloqueada; a mídia, não. As teclas não chegam mais ao app em foco.
- O ícone de som da barra acompanha na consulta seguinte. O aviso flutuante (OSD) veio depois, na seção "Aviso de volume e brilho (A23, OSD)".

## Calculadora, etapa 2: unidades e moedas nas notas (E3b, parte 11)

- O motor das notas ganhou quantidades com unidade e dinheiro (`src/calculator/notes/`, com o reconhecimento em `words.rs`): "10 km em milhas =" dá 6,21371192237 mi; "5 km + 300 m =" dá 5,3 km (a primeira unidade vence e um número solto entra nela: "R$ 1.200 + 300 =" dá R$ 1.500,00); "1 h 30 min em min =" e "1h30min em min =" dão 90 min; "1/2 kg em g =" dá 500 g; "25 °C em °F =" dá 77 °F e "20 °C + 5 °C =" dá 25 °C; × e ÷ por número mantêm a unidade; "10 km / 2 km =" dá 5; variáveis guardam quantidades ("d = 5 km", depois "d em m =" dá 5.000 m); "°" sozinho é o grau de ângulo. Contas que criariam outra grandeza (km ÷ h, m × m) dão "Conta entre unidades diferentes: ainda não"; somar grandezas diferentes dá erro explicado.
- Moedas: prefixos R$, US$, $, €, £, ¥ (e CA$, AU$, CN¥...), nomes, plurais e códigos depois de número ("100 usd em brl ="); a conversão usa as mesmas cotações do conversor; sem cotação, o erro diz qual falta e a data da última. Uma nota que converte moedas pede as cotações ao Banco Central (com a pergunta da primeira vez) e é recalculada quando elas chegam; a linha de estado mostra "Cotações: BCB · 21/10/2026".
- Unidade ou moeda pelo nome só vale depois de um número ou como alvo de "em/para/→": "a", "m", "min", "real" da prosa continuam prosa ("De 2 a 5 × 3 =" dá 15).
- Revisado (11 achados corrigidos, entre eles unidade depois de parênteses e variáveis, símbolos com letras, desempenho e diferença de temperaturas). Bancada: 500 linhas em ~1 ms, 5.000 em ~11 ms.

## Calculadora completa: fechamento da E3b (parte 12)

- Conferência visual em 1366×768, em escala 1,25 e nos temas claro e escuro: teclado, conversor, seletor de unidades, Moeda (faixa, pergunta, aviso de rede, janela de cotações na Básica de 250 pt) e Notas. Achado e corrigido na conferência: buscar "peso" no seletor punha todas as unidades de massa à frente das moedas (o apelido "peso" da Massa contava como palavra exata de cada unidade); agora os apelidos da categoria só entram na busca, e "peso" acha primeiro o Peso argentino.
- A E3b fica feita. Ficam para depois (registrados no plano da etapa 2): a reserva das cotações no Banco Central Europeu (opcional), o resultado no meio da frase e inserir o resultado como texto nas notas, contas que criam outra grandeza (km ÷ h), "Janela → Nova janela" e a quebra automática de linha nas notas, e o buscador do mide usando o avaliador das notas.

## Captura de tela por tela e em escala fracionária (B22, passos 1 e 2)

- Compositor: o pedido de captura virou uma lista por tela (`screenshot_requests`), e cada tela salva o próprio quadro (sem o cursor) quando desenha. O comando `screenshot` ganhou duas formas, além da de antes (`screenshot <arquivo>`, a tela principal): `screenshot tela NOME <arquivo>` (uma tela; nome errado responde "erro: tela não encontrada") e `screenshot all <prefixo>` (todas, em `<prefixo>-NOME.png`, com uma linha por tela na resposta: nome, posição e tamanho em pontos no desktop, escala, `principal|-` e o caminho). Espelhando as telas, só a principal. A leitura do comando (`parse_screenshot`) e a linha de cada tela (`screen_line`) são funções puras, com testes.
- Captura (`mide-screenshot`), ainda numa camada só (na tela principal): pede `screenshot all` e guarda cada tela (`Shot`) com a imagem em pixels (para o arquivo) e uma cópia no tamanho em pontos (para mostrar e escurecer). A seleção, as marcações e as janelas do modo Janela ficam em pontos no espaço do desktop. O arquivo sai de `compose`: cada tela que a área toca entra na maior escala entre elas, o que não é de nenhuma tela sai preto, e as marcações engrossam junto com a escala. O painel fica centrado pelo tamanho da tela em pontos.
- Corrige o bug em escala fracionária: numa tela em 1,25 a tela não escurecia (o escurecido, em pixels, não cabia na camada, em pontos) e o recorte saía do lugar errado (a área em pontos era recortada da imagem em pixels). Agora a área (300, 200)–(700, 450) numa tela de 1920x1080 em 1,25 sai com 500x313 pixels, do lugar certo.
- Compositor antigo (atualizado sem `restart all`): ele responde `ok` ao `screenshot all` (e só registra no log que não conseguiu gravar); a Captura volta ao `screenshot <arquivo>` com a posição e a escala da principal pelo comando `outputs`.
- Nitidez: o que se vê na camada numa tela de escala fracionária é a imagem reduzida e ampliada de novo pelo compositor (um pouco suave); o arquivo sai nos pixels da tela.
- Ainda não (próximos passos da B22): camadas nas outras telas (a seleção só acontece na principal), área ajustável com bolinhas, "Tela inteira" perguntando qual tela, ⌘⇧3 com várias telas e gravação de área em outra tela.

## mide-ui em todas as telas (B22, passos 3 e 4)

- Geometria das telas no kit (`src/kit/screens.rs`, sem Wayland, com testes): `Screen` (nome, origem no desktop, tamanho em pontos, escala e se é a principal) com `rect`, `contains`, `to_local` e `to_global`; `screen_at` (tela sob um ponto global, `None` num buraco), `union` (retângulo de todas), `dedupe_mirror` (telas espelhadas viram uma, fica a principal; 2 pontos de folga, porque a cópia ajustada fica com 769 pontos de altura), `primary_first`, `to_main` (ponto de uma superfície nas coordenadas da principal) e `parse_outputs` (lê o comando `outputs`).
- `Window::on_every_output()`, junto com `Window::overlay`: além da camada principal (criada como antes, que o compositor põe na tela principal, com o teclado), o app ganha uma camada em cada outra tela (`<namespace>@<TELA>`, sem teclado, para duas camadas não disputarem o foco). A tela principal vem da linha `principal` do comando `outputs` do canal de controle, casada pelo nome com a saída do Wayland (sem resposta, a primeira). Monitores que entram e saem ganham e perdem a camada com o app aberto; a camada de outra tela fechada pelo compositor não fecha o app (só a principal fecha).
- O mesmo `view` desenha cada tela: `ui.screen()` diz qual é, `ui.mirror()` é verdadeiro nos passes das outras telas e a lógica do app fica no passe da principal. O ponteiro de qualquer camada chega ao app nas coordenadas da principal (pode cair fora dela) e em coordenadas globais por `ui.pointer_global()`; `ui.screens()` lista todas, a principal primeiro. Os passes das outras telas guardam e devolvem o estado da principal (entrada, botão apertado, vidro, área de clique, fechar, título, tamanho, área de transferência), são desenhados antes da saída por "quadro igual" (a principal pode não mudar quando o ponteiro anda na outra tela) e só mandam o quadro de uma tela quando ele muda, com o dano só da parte mudada.
- As outras telas desenham em escala 1 (o compositor amplia nas telas com escala); a escala nativa por camada fica para depois.
- Corrigido no compositor (achado pelo cenário de desligar e religar a tela com o app aberto): a tela desligada ou desconectada continuava anunciada aos apps (o global `wl_output` nunca era removido, no DRM e nas telas de teste); ao religar, os apps viam duas saídas com o mesmo nome, e uma camada pedida na antiga ia parar na principal. Agora o global é escondido ao desligar e removido de vez na mudança de telas seguinte (`outputs::retire_global`/`sweep_globals`).
- Apps de hoje não mudam: sem a opção, não há camadas extras, a origem é (0, 0) e o ponteiro segue o caminho de antes; a tela de bloqueio continua com o código dela. Nenhum app usa a opção ainda (a Captura é o passo 5).
- Exemplo `examples/kit-telas.rs`: uma camada escurecida em cada tela com o nome dela; registra cliques e arrastos em coordenadas globais. Prova a pega implícita do compositor: arrastar de uma tela para a outra mantém o ponteiro com a camada onde o botão desceu, nos dois sentidos e com a principal à direita.

## Captura em todas as telas e área ajustável (B22, passos 5 e 6)

- A Captura (`mide-screenshot`) usa `Window::on_every_output`: uma camada em cada tela. O mesmo `view` desenha cada uma com a parte dela, deslocada pela origem da tela: a captura congelada daquela tela escurecida, a área escolhida clara, o contorno, as marcações e as bolinhas. O rótulo do tamanho fica na tela onde está o canto de cima à esquerda da área. Teclas, ponteiro e painel só no passe da camada principal (`!ui.mirror()`), e o painel fica só na tela dela.
- A seleção, as marcações e o modo Janela usam o ponteiro global (`ui.pointer_global()`): a área pode ser escolhida em qualquer tela e atravessar de uma para a outra, nos dois sentidos; uma janela na outra tela pode ser escolhida no modo Janela. A área fica dentro do retângulo de todas as telas; na gravação (⌘⇧5, Área), por enquanto dentro da tela principal (a gravação de área em outra tela é o passo 8).
- Área ajustável: nova ferramenta **Ajustar**, a padrão (primeira da segunda linha do painel, antes de Seta, Círculo e Quadrado). Com ela, arrastar dentro da área muda o lugar da área; nas bolinhas (4 pontas e o meio dos 4 lados, na cor de destaque do tema com anel branco), muda o tamanho, com o lado oposto parado. Passar de um lado para o outro vira a área, o mínimo é 2 pontos e nada sai das telas. Com Seta, Círculo ou Quadrado, arrastar dentro da área desenha, como antes. Mover ou mudar o tamanho não move as marcações já feitas. Clicar fora da área escolhe outra (e apaga as marcações). Na gravação (⌘⇧5, Área) a área também se ajusta (dentro, move).
- O ⌘⇧4 continua sem bolinhas: ao soltar o mouse, salva e copia (também atravessando as telas).
- Funções puras com testes: `handles`, `handle_at` (até 10 pontos do centro, pontas antes dos meios), `resize_area`, `moved`, `clamp_point` e `draw_handles`.
- Log `captura: área LxA em (X, Y) [LxA px]` a cada área escolhida, movida ou redimensionada (para a bateria) e `captura: ferramenta NOME` ao trocar de ferramenta.
- Achados e corrigidos na conferência visual: a camada principal mostrava a área do quadro anterior depois de soltar o mouse (o desenho vem antes da lógica no `view`; agora apertar e soltar pedem mais um quadro); a sombra do rótulo do tamanho escurecia as bolinhas de cima (as bolinhas passaram a ser desenhadas por último). O anel da cor escolhida no painel usa a cor de destaque do tema (antes, um azul fixo).
- Ainda não (próximos passos da B22): "Tela inteira" perguntando qual tela, ⌘⇧3 com várias telas, gravação de área em outra tela e o cenário com a segunda tela em escala 1,25.

## Tela inteira, ⌘⇧3 e gravação com vários monitores, e escalas diferentes (B22, passos 7 a 9)

- **Tela inteira com mais de uma tela** (`Mode::PickScreen`): o botão "Tela inteira" pergunta qual tela. Todas ficam escuras; a que está sob o ponteiro fica clara, com um contorno na cor de destaque e um rótulo em vidro no meio ("Clique para capturar esta tela", com o nome e o tamanho em pixels). O clique escolhe a tela (a área vira ela inteira, e Copiar/Salvar levam a imagem dela, em pixels); Esc volta para a Seleção. Com uma tela só, "Tela inteira" é ela, sem perguntar (como antes).
- **⌘⇧3 com várias telas** (decisão tomada no plano): um arquivo por tela, com o nome da tela no fim (`Captura de tela 2026-10-23 10-00-00 (HDMI-A-1).png`), e a imagem da tela principal vai para a área de transferência. Um aviso só ("Capturas salvas", N telas). Com uma tela, o nome de antes.
- **⌘⇧4** já atravessava as telas (passo 6); agora também conferido numa área toda na segunda tela.
- **⌘⇧5 (gravar) com várias telas:** a gravação é de uma tela só (o compositor grava por saída). "Área" funciona em qualquer tela e fica presa à tela onde o arrasto começou (não atravessa; mover e as bolinhas também ficam nela); o pedido vai com a área em pontos daquela tela e o nome dela: `record start 134 300 300 200 tela HEADLESS-2 sistema` (`record_target` e `record_command`). "Tela inteira" com várias telas é o mesmo `PickScreen` ("Clique para gravar esta tela"), e o clique já começa a gravar a tela escolhida (como no Mac); Gravar ou Enter sem escolher grava a principal. Ao abrir o ⌘⇧5 com várias telas, ele já está escolhendo a tela. Com uma tela, o comando sai como antes (sem `tela`).
- **Escalas diferentes:** com a segunda tela em 1,25, uma área nela sai em pixels daquela tela (200x200 pontos → 250x250), do lugar certo; atravessando, o arquivo sai na maior escala entre as telas que a área toca e a parte da tela de escala menor é ampliada (fica um pouco menos nítida que a outra). A gravação de uma área numa tela em 1,25 vai em pixels (300x200 pontos → 374x250, lados pares).
- Nitidez: a camada da Captura desenha em escala 1 (`fixed_scale`); numa tela em escala fracionária, o que se vê durante a escolha fica um pouco suave, mas o arquivo sai em pixels da tela.
- Funções puras com testes: `screen_index_at`, `screen_index_near`, `record_target`, `record_command`, `shot_file_name`; `Capture::choose_full`/`pick_screen`. No compositor, teste do pedido com `tela NOME`.
- Logs para a bateria: `captura: tela NOME escolhida`, `captura: escolha da tela cancelada`, `captura rápida da tela inteira (N tela(s), ...)`.
- Borda comum entre telas (achado da revisão): para escolher a tela, o ponto conta como da tela que começa nele (teste semiaberto `contains_half_open`, usado por `screen_index_at`, `screen_index_near` e o destaque do `PickScreen`). Antes, com o ponteiro em x=1366 (primeira coluna da segunda tela), as duas telas ficavam destacadas, o clique escolhia a primeira e a Área do ⌘⇧5 começada ali saía com largura 0. Teste `borda_comum_e_da_tela_que_comeca_nela`.
- Fica para o teste do usuário (por isso a B22 segue `[~]`): os dois monitores de verdade, com escalas diferentes.

## Terminal: grade, linhas de quadro, powerline e Nerd Fonts (E1b)

O usuário mandou fotos do nvim (Neo-tree e lualine) e do prompt do bash com quatro defeitos. Reproduzidos com uma amostra (`printf` de quadros, blocos, setas, ícones e "Projetos my-text-game" com cores e negrito) e quadros salvos, as causas foram:

- **Espaços no meio das palavras ("Proj eto s", "my-text- game"):** o texto em negrito (nomes de pasta do Neo-tree, partes da lualine) era pedido ao cosmic-text com peso 700. Numa família sem negrito (a CodeNewRoman Nerd Font Mono, por exemplo, só tem o normal), o cosmic-text procura o peso em outra fonte e acha uma proporcional (Noto Sans Bold, DejaVu Sans): o "j" dela tem 5 pixels de avanço numa célula de 9, e as letras ficam soltas na grade. Agora o terminal escolhe o rosto da própria família (`MonoFace`: o peso e o estilo mais perto que ela tem, sempre de largura normal) e imita o que faltar: negrito desenhado duas vezes, um pixel ao lado; itálico inclinado (`FAKE_ITALIC` do cosmic-text).
- **Linhas de quadro com falhas e sem se encontrar:** os caracteres de quadro vinham da fonte, com a altura do desenho dela (menor que a célula de 1,3 em) e o avanço dela (7,8 pixels numa célula de 8). Agora `src/terminal/boxdraw.rs` desenha U+2500–U+257F na célula: cada caractere vira braços (cima, direita, baixo, esquerda) finos, grossos ou duplos, em faixas calculadas do mesmo jeito em todas as células (as linhas das vizinhas caem nos mesmos pixels), com os encontros de linhas duplas certos (╔ ╬ ╦ ╢ ╒), tracejados, arcos (╭╮╯╰, um quarto de círculo ligando os meios das bordas) e diagonais.
- **Blocos com frestas e setas do powerline desalinhadas:** também vinham da fonte. Os blocos (U+2580–U+259F: metades, oitavos, quadrantes e sombreados) e o powerline (U+E0B0–U+E0BF: setas cheias e finas, meios-círculos, cantos e diagonais) agora cobrem a célula inteira, com as bordas em pixels inteiros (▀ e ▄ juntos dão exatamente a célula) e a coluna da borda reta das setas toda pintada.
- **Ícones cortados ou fora da célula:** cada célula era um texto separado, com a linha de base da fonte de cada glifo (o ícone de uma Nerd Font de reserva ficava um pixel acima das letras), sem limite de tamanho (os ícones das Nerd Fonts sem "Mono" no nome têm 1,5 a 2 células de largura) e, sem Nerd Font na família escolhida, de qualquer fonte com algo naquele ponto da área privada (Material Icons, Tabler: outro desenho). Agora `Text::draw_cell` desenha os glifos com o SwashCache na linha de base da fonte principal; ícones (área privada) vêm de uma Nerd Font instalada quando a família não tem o ícone; ícone maior que o espaço é reduzido: uma célula, ou duas quando a seguinte está livre (como nos outros terminais; a tela continua contando uma célula, como o wcwidth e o nvim), começando na própria célula e com uma folga antes do texto seguinte; nunca passa da altura da linha.
- **Grade com a largura da fonte:** a célula é o avanço da fonte arredondado (`Text::mono_cell`, também com a altura da fonte quando maior que 1,3 em), e cada letra é centrada na célula pelo avanço.
- **Fonte padrão do sistema:** sem fonte escolhida, o cosmic-text procurava sempre a "Noto Sans Mono". Agora vale a do fontconfig (`fc-match monospace`, DejaVu Sans Mono aqui), ou uma das conhecidas, ou a primeira de largura fixa (também no editor de texto, que usa a mesma fonte de largura fixa).
- **Nerd Fonts na lista das Preferências:** as que não se declaram de largura fixa (a "Cousine Nerd Font": os ícones largos tiram o aviso do arquivo) entram se "i", "M", "W" e "." tiverem a mesma largura; antes, escolhida no arquivo, era ignorada sem aviso.
- Testes: `boxdraw` (8), `ui::text` (5 novos), `width` (1), `mide-terminal` (1) e a seção nova do `tests/ui.sh` com o conferidor de pixels (`tests/data/terminal/`). Fica `[~]` até o usuário conferir com o nvim dele (Neo-tree e lualine) e o prompt do bash.
- **Confirmado pelo usuário (2026-10-23):** com Nerd Font, o terminal desenha certo (mide em janela no Debian com Cinnamon/X11).

## Apps na GPU e captura por dmabuf (A25, bug urgente)

O problema (diagnóstico na sessão do usuário): o compositor não oferecia o protocolo `zwp_linux_dmabuf_v1`, o jeito de um app Wayland entregar ao compositor uma imagem que já está na placa de vídeo. Sem ele, o Mesa não tem como usar a GPU e todo app com OpenGL/Vulkan desenhava no processador (llvmpipe): o OBS gastava ~27% de CPU parado e mostrava a captura preta, e o mesmo valia para Chrome/Electron, jogos e o XWayland.

- **`linux-dmabuf` no compositor** (`src/compositor/dmabuf.rs`): o global sai na versão 5 com o "feedback" padrão, que diz aos apps qual é a placa principal (o render node, `main_device`) e quais formatos e modificadores o renderizador do mide sabe importar. O Mesa e o portal de captura usam o `main_device` para achar a placa. Cada buffer que um app cria é importado na hora no renderizador; se a importação falha, o app recebe `failed` e pode tentar outro formato. O desenho das janelas não mudou: o Smithay já sabia desenhar buffers dmabuf, faltava só anunciar o protocolo.
- **Nos três backends:** DRM (render node da placa aberta pela sessão; a tranche de scanout fica para o A18), sem tela (o próprio render node dos testes) e winit (a placa por trás do EGL do desktop de baixo; sem ela, fica sem o protocolo, que é só desenvolvimento). Sem GPU (renderizador sem importação de dmabuf), o protocolo não é anunciado e os apps continuam por memória compartilhada, como antes. O motivo vai para o log.
- **`MIDE_NO_DMABUF=1`:** variável de diagnóstico que não anuncia o protocolo, para o caso de algum driver dar problema na sessão de verdade (não é opção do usuário).
- **Captura por dmabuf** (`src/compositor/screencopy.rs`): com o protocolo ligado, o portal (`xdg-desktop-portal-wlr`, o que o OBS e o navegador usam) passa a entregar buffers na GPU. O mide copia o quadro para eles na própria GPU (`glBlitFramebuffer`, sem passar pela memória) e espera a cópia terminar por uma cerca do EGL antes de avisar o app (sem isso o quadro podia sair rasgado ou preto). O destino de cada buffer é preparado fora do quadro, quando o app pede a cópia (o Smithay guarda e o portal reaproveita os mesmos buffers). O caminho por memória compartilhada (o `grim`) continua igual, e a leitura dos pixels só acontece quando algum pedido é por memória.
- **winit:** a cópia sai de pé também com a janela invertida do GL (destino de cabeça para baixo no blit). Achado e corrigido no caminho: no winit, qualquer leitura dos pixels do quadro (o `grim`, a gravação) deixava o contexto do EGL sem a janela e com a leitura desligada (`glReadBuffer(GL_NONE)`, do Smithay); a troca de buffers seguinte falhava ("context lost") e o mide parava de desenhar, e uma cópia por dmabuf depois disso saía preta. Agora um quadro vazio liga a janela de novo (`screencopy::reattach_window`) quando houve captura ou gravação.
- **Gravação nativa (⌘⇧5, A21):** sem mudança; continua lendo o quadro do compositor.
- **Exemplo `examples/mide-screencopy-dmabuf.rs`:** faz o que o portal faz, sem o portal nem o PipeWire: acha a placa pelo feedback, cria um buffer na GPU (linear, com um modificador escolhido ou com os que a placa prefere), pede a tela ou uma região e lê o resultado importando o buffer no EGL (como o OBS lê), e salva um PNG. `--modifiers` lista os modificadores que o mide aceita.
- **`data/mide-check`:** dentro da sessão, mostra se os apps Wayland usam a GPU (pelo `eglinfo`).
- Na máquina do trabalho (Intel Alder Lake, backend sem tela): `eglinfo` de um app Wayland passou de `llvmpipe` para `Mesa Intel(R) Graphics (ADL GT2)`, o `glxinfo` pelo XWayland também, e o `glxgears` roda a ~58 quadros/s na placa. Falta a conferência na sessão de verdade (OBS, Chrome, gravação), por isso o A25 segue `[~]`.


## Arquivos lembra a visualização (B21)

- **Por pasta, como no Finder:** quem troca uma pasta para lista (ou ícones) ou muda a ordenação (coluna e sentido, clicando no cabeçalho da lista) encontra a pasta igual na próxima vez que abri-la, também em outra janela do Arquivos e depois de reiniciar o PC. Vale ao abrir o app, ao entrar numa pasta e ao voltar/avançar.
- **Padrão das pastas nunca ajustadas:** a última escolha feita em qualquer pasta (decisão desta etapa: é o que a pessoa espera depois de mudar a visualização, e evita uma tela só para "padrão"). A Lixeira, sempre em lista, guarda só a ordenação dela e não muda o padrão. O Arquivos não tem tamanho de ícones ajustável, então não há o que guardar disso.
- **Onde fica:** `~/.local/state/mide/files-view.toml` (respeita `XDG_STATE_HOME`; é estado do app, como a sessão do Terminal, não configuração). Módulo `mide::files_view` (`ViewMemory`), separado da interface e testado sem tela.
- **Seguro e com limite:** gravado num temporário ao lado e trocado de uma vez; antes de gravar, relê o disco (duas janelas do Arquivos não apagam a escolha uma da outra). No máximo 500 pastas: as ajustadas há mais tempo saem. A existência da pasta não é conferida (correção da revisão): pendrive desconectado ou rede desmontada não apagam as escolhas, e um compartilhamento travado não congela a janela; o limite de 500 basta para não crescer. Uma pasta renomeada abre com o padrão. A chave é o caminho normalizado só no texto (absoluto, sem `.`, barra repetida ou no fim: `mide-files ~/Downloads/` e `~/Downloads` são a mesma pasta), e nomes que não são UTF-8 viram `bytes:` com `%XX`, sem perda. Campo faltando numa entrada toma o padrão; arquivo ilegível é guardado como `files-view.toml.bak` antes de gravar o novo. Coluna inválida vira Nome, sem erro.
- **Testes:** os cenários (`tests/scenario.sh`) agora usam um `XDG_STATE_HOME` próprio, limpo a cada cenário (antes o estado dos apps de teste ia para a pasta de verdade); a seção nova `tests/ui/25-arquivos-visualizacao.sh` guarda o estado entre os cenários dela.

## Apps do mide como padrão do sistema (B25)

- **Apps padrão só na sessão do mide:** a escolha das Configurações → Apps padrão agora vai para `~/.config/mide-mimeapps.list`, que o `gio open`, o `xdg-open` e os navegadores leem antes do `mimeapps.list` geral **só** com `XDG_CURRENT_DESKTOP=mide` (padrão freedesktop por desktop). Antes ia para o `mimeapps.list` geral e mudava o Cinnamon. A leitura (`default_apps::current`) segue a ordem do GLib (em cada pasta, o do mide antes do geral). Ao entrar na sessão, o mide grava no arquivo dele o Arquivos para pastas e o Editor de Texto para textos, só nos tipos ainda sem escolha (nunca troca o que a pessoa escolheu). `data/applications/mide-mimeapps.list` traz os mesmos padrões como reserva (essa pasta só entra no `XDG_DATA_DIRS` da sessão do mide). A tela de Apps padrão diz que a escolha vale só no mide.
- **Correção:** o próprio mide (`places::open`: área de trabalho, dock, busca) lia as escolhas de outros desktops no `mimeapps.list` geral e abria pastas no Dolphin e textos no TextEditor. Agora só a escolha feita no mide tira pastas e textos dos apps do mide.
- **Arquivos abre com o item escolhido:** `mide-files --select itens...` abre a pasta dos itens com eles escolhidos e a lista (ou a grade) rola até o primeiro; um arquivo passado como argumento (também `file://` com `%20` e acentos) faz o mesmo (antes caía na pasta pessoal). `mide-files --info item` mostra as informações. Componente novo no mide-ui: `ui.reveal(rect)` rola a área em volta até o item (também ao andar pelas setas e ao trocar ícones/lista).
- **Obter informações:** no menu de contexto do item e em Ctrl+I: nome, tipo (com o MIME), tamanho (de pastas, a quantidade de itens), local, data de modificação e permissões (`files::info_lines`).
- **"Mostrar na pasta" abre o Arquivos (`org.freedesktop.FileManager1`):** programa novo `mide-portal`, iniciado pelo compositor **só na sessão do mide** (ou com `MIDE_PORTAL_FORCE=1` nos testes) e reiniciado pelo `mide-ctl restart shell`. Atende `ShowFolders`, `ShowItems` (itens da mesma pasta numa janela só, com eles escolhidos) e `ShowItemProperties`; a Lixeira (`trash:`) abre a Lixeira; outros endereços (`sftp:`) são recusados com aviso; o `startup_id` vai como token de ativação. O nome é pedido em tempo de execução, sem arquivo de ativação do D-Bus (que valeria no Cinnamon): com o Nemo já no nome, pede para trocar e, se ele não deixar, fica na fila. Sai sozinho quando o compositor que o abriu termina (o nome não fica preso depois da sessão).
- **Seletor de arquivos do mide nos apps (portal `FileChooser`):** o `mide-portal` também é o backend `org.freedesktop.impl.portal.FileChooser` (nome `org.freedesktop.impl.portal.desktop.mide`, versão 4: `OpenFile`, `SaveFile`, `SaveFiles`, com o `Request.Close`). Cada pedido abre o `mide-chooser`, janela nova do mide-ui com o seletor ocupando a janela, no meio da tela (regra do compositor para `app_id=mide-chooser`). As regras ficam em `mide::portal` (sem D-Bus nem janela): opções (`multiple`, `directory`, `filters` por nome e por MIME, `current_filter`, `choices`, `current_folder`, `current_name`, `current_file`, `files`, `accept_label`) viram argumentos do `mide-chooser`, e a saída dele vira a resposta (`uris` em `file://` com percent-encoding, `choices`, `current_filter`, `writable`). O pedido roda numa thread: o barramento continua atendendo (o `Close` chega com o seletor aberto).
- **`FileChooser` do mide-ui:** vários arquivos (`.multiple`, Ctrl e Shift+clique, `chosen()`), filtros com nome em lista ("Mostrar"; padrões de nome sem diferenciar maiúsculas, com `*`, `?` e `[...]`, ou tipos MIME como `image/*`), opções extras (caixa de marcar ou lista), texto do botão, "salvar vários" (escolhe a pasta, pergunta antes de substituir) e o modo de janela inteira (`.embedded`). O `.extensions` dos apps (Editor, Calculadora) continua igual.
- **Como o portal acha o seletor do mide:** `data/xdg-desktop-portal/portals/mide.portal` (`UseIn=mide`) e, no `mide-portals.conf`, `FileChooser=mide;gtk;` (o do GTK de reserva). O `xdg-desktop-portal` só lê os `.portal` de `/usr/share/xdg-desktop-portal/portals` ou de `XDG_DESKTOP_PORTAL_DIR`: sem o arquivo instalado no sistema (precisa de sudo), a sessão monta `~/.local/share/mide/xdg-desktop-portal/portals` com links para os do sistema e o do mide, publica a variável junto com o resto do ambiente e a tira do systemd do usuário ao sair (também o `mide-session`, mesmo se o mide cair), para não valer numa sessão do Cinnamon aberta depois. O `mide-update` grava a ativação do backend (`~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.mide.service`, `mide-portal --portal-only`, que sai depois de 10 minutos sem pedidos); só é chamada com `XDG_CURRENT_DESKTOP=mide`.
- **Apps que usam o portal:** Chrome/Chromium e apps GTK 4 usam sozinhos; o `mide-session` exporta `GTK_USE_PORTAL=1` (apps GTK 3 e o Firefox fora do Flatpak), só no ambiente da sessão (não vai para o systemd).
- **Conferência:** `data/mide-check` mostra o app de pastas e de textos na sessão do mide, se o `mide.portal` está instalado e a ativação do seletor; dentro da sessão, quem tem o `FileManager1`, se o portal acha o `mide.portal` e se o seletor está no barramento.
- **Fica para depois:** ligar o seletor à janela do app que pediu (`parent_window`: `xdg-foreign` no compositor e no mide-ui, filho por cima do pai); imagens (depende do editor da B23) e compactados (E4) como padrão.

## Miniatura da captura e Editor de Capturas (B23)

- **Miniatura no canto:** depois do ⌘⇧4, do ⌘⇧3 (com várias telas, a da tela principal) e do "Salvar" (Ctrl+S) da Captura, a imagem fica salva em Imagens/Capturas de tela, como antes, e uma miniatura aparece no canto de baixo à direita da tela principal, acima da dock, com moldura branca, cantos arredondados e sombra. Some sozinha em 5 segundos; com o ponteiro em cima (ou o menu aberto) espera mais 2 s depois que ele sai. "Copiar" da Captura (sem arquivo) não mostra miniatura. A cópia para a área de transferência continua igual.
- **Na miniatura:** clique abre a captura no editor; clique direito abre o menu (Abrir no editor, Mostrar no Arquivos, Copiar, Mover para a Lixeira); arrastar para a direita (para fora da tela) faz ela sumir na hora, com o arquivo salvo (como no Mac). Ela não pega o teclado (não tira o foco de quem está digitando) e só a área dela recebe cliques.
- **Movimento:** entra esmaecendo e deslizando 8 pontos da borda direita (160 ms) e sai do mesmo jeito (120 ms), o efeito "Surgir" do `docs/design.md` (tabelas atualizadas); o interruptor é "Transições suaves" em Configurações → Efeitos (a explicação dele cita a miniatura).
- **Uma de cada vez:** uma captura nova fecha a miniatura anterior antes de capturar (para ela não sair na imagem): o PID da miniatura fica num arquivo da sessão (`mide::markup::thumbnail_pid_file`, com o nome do socket) e a captura grava o dela ali; a miniatura confere a cada quadro e sai.
- **Editor de Capturas (`mide-screenshot-editor`):** app do mide-ui que abre um PNG ou JPEG. Recortar (botão, Ctrl+K ou R) com a área ajustável da Captura (bolinhas na cor de destaque, arrastar dentro move, fora começa outra; Enter ou o botão "Recortar" aplica, Esc cancela); Lápis (desenho livre), Seta, Quadrado e Círculo (L, S, Q, C) nas seis cores da Captura; desfazer e refazer (também o recorte: nada é apagado da imagem original, o recorte é só uma edição); Salvar (Ctrl+S, substitui o arquivo, no formato dele, gravando num temporário e trocando de uma vez), Salvar como… (seletor de arquivos do mide-ui), Copiar (Ctrl+C, pelo compositor), Mover para a Lixeira (Ctrl+Delete, fecha a janela) e Mostrar no Arquivos. Menus na barra: Arquivo, Editar, Ferramentas e Janela. Fechar com alterações pergunta se salva. Sem arquivo, abre o seletor (Imagens/Capturas de tela). A imagem cabe na janela sem ampliar; a versão reduzida para a tela só é refeita quando algo muda. O traço engrossa em imagens grandes (4 pixels até 1600 de lado).
- **"Abrir com":** `data/applications/mide-screenshot-editor.desktop` (PNG e JPEG), fora do launcher (`NoDisplay`). O "Abrir com" do Arquivos passou a listar também os apps `NoDisplay` que abrem o tipo (`apps::load_handlers`; pela especificação, eles continuam abrindo os tipos deles). Não virou o padrão das imagens (é um editor, não um visualizador).
- **Código comum:** `src/documents/markup.rs` (lib `mide::markup`) com as cores, as marcações (agora também o desenho livre, `draw_mark`) e a área ajustável com bolinhas, usados pela Captura e pelo editor (a Captura não mudou de comportamento). mide-ui: `Window::corner` (camada pequena no canto, sem teclado), `Ui::menu_open` e `Ui::close_menu` (menu de contexto numa camada pequena).
- **Correções da revisão (2026-10-23):** em telas 2x ou fracionárias, o editor e a miniatura mostram a imagem com um pixel dela por pixel da tela (antes ficava ampliada e borrada); a miniatura apertada perto da borda direita some ao chegar à borda (antes pedia 40 pontos de arrasto que não cabiam); a captura só espera a miniatura anterior sair quando o PID do arquivo é mesmo de uma miniatura (linha de comando com `--miniatura`) e apaga o arquivo depois (antes esperava 400 ms à toa com a Captura aberta); desfazer até o estado salvo não pergunta mais "Salvar as alterações?"; "Salvar como" com nome sem extensão ou de outro formato ganha `.png`; com imagens grandes, uma marcação nova é desenhada só ela, a redução para a tela começa da imagem sem copiar, e redimensionar a janela estica a imagem reduzida anterior e refaz a boa quando o tamanho para de mudar (150 ms).
- **Ficam para depois:** arrastar a miniatura para outro app (depende do arrastar entre apps, Wayland DnD), interruptor para não mostrar a miniatura (como a opção do Mac), texto e destaque no editor, zoom no editor.

## Aviso de volume e brilho (A23, OSD)

- Ao apertar volume +/−, mudo, microfone mudo ou brilho +/−, aparece um aviso no meio, embaixo da tela onde está o ponteiro (acima da dock; espelhando as telas, em todas): painel de 260x48 pontos com cantos de 14, em vidro de painel (desfoque + véu claro a 70%, ou grafite no tema escuro; opaco com o vidro desligado) e contorno fino. Dentro: o ícone (alto-falante com 0 a 3 ondas conforme o nível e cortado no mudo; microfone, cortado quando mudo; sol), a barra de nível contínua no azul de destaque (cinza no mudo) e o valor ("55%", "Mudo"); no microfone, no lugar da barra, "Microfone desligado"/"Microfone ligado".
- Entra esmaecendo e subindo 8 px (160 ms), fica 1,5 s depois da última tecla e sai esmaecendo (200 ms) (`src/shell/motion.rs`: `OSD_APPEAR`, `OSD_HOLD`, `OSD_FADE`); com "Transições suaves" desligado, aparece e some de uma vez. Apertos seguidos só trocam o valor do mesmo aviso (sem entrar de novo).
- **Onde é desenhado (decisão):** no próprio compositor, como o alternador de janelas (`src/compositor/osd.rs`, chamado pela cena em `render.rs`). É um elemento da cena, sem cliente: não pega teclado nem clique, não abre programa e aparece também por cima da tela de bloqueio (volume, mudo, microfone e brilho, as teclas que já valiam com a tela bloqueada). Um cliente de camada (Overlay) não apareceria com a tela bloqueada, porque nada além da tela de bloqueio é desenhado.
- O nível é o de verdade: a tecla entra na fila de uma thread só do aviso (os apertos rodam em ordem, então a última leitura é sempre a do último aperto; sem a thread, a tecla ainda vale, sem aviso), que roda o comando (agora `volume_step`, `toggle_mute`, `toggle_mic_mute` e `brightness_step` esperam o comando), lê o nível que ficou (`system::read_volume`, `read_mic_muted`, `read_brightness`) e manda ao compositor por um canal do calloop; resposta de um aperto mais antigo é ignorada. Um relógio do calloop acorda o desenho para o aviso sair (parado, o compositor não desenha). Sem nível (sem áudio, monitor sem luz de fundo), não aparece aviso. Nos testes (`MIDE_SYSTEM_DRY_RUN`), os níveis são simulados (volume 50%, brilho 70%) e mudam com as teclas.
- Ícones desenhados pelo mide com o `tiny-skia` (nada copiado), em cache por tipo, ondas, mudo, tema e escala; o texto usa o mesmo desenho dos títulos das janelas.
- **Capturas (decisão):** o aviso fica fora das capturas de tela do mide (Print, ⌘⇧3/⌘⇧4), como o cursor; nas gravações (⌘⇧5) e nas capturas pedidas pelos apps (screencopy: OBS, grim) ele aparece, como o cursor nas gravações.
- Com a tela bloqueada não há vidro atrás do aviso (o caminho do bloqueio não desfoca regiões): o véu fica opaco (96%), para o texto continuar legível.
- Os elementos do aviso têm contagem própria no cache de elementos das decorações (`decorations::set_group(GROUP_OSD)`): o aviso aparecendo ou sumindo não muda a identidade das molduras das janelas, da dock e das prévias, e o rastreador de dano não redesenha a tela toda nesses quadros.
- Log: `osd: aparece na tela NOME`, `osd: volume 55%` (ou `(mudo)`, `brilho 75%`, `microfone desligado`) e `osd: escondido`.

## Senha de administrador gráfica (C7)

- **`mide-sudo` (programa novo):** `mide-sudo [--name NOME] [--icon ÍCONE] [--gui] <programa> [argumentos]` roda o programa como root pedindo a senha numa janela do mide, para usar em `.desktop` e scripts sem terminal (`Exec=mide-sudo --name XAMPP /opt/lampp/manager-linux-x64.run`). Por baixo é o `sudo -A` com o `mide-askpass` como `SUDO_ASKPASS`: quem confere a senha é o sudo (PAM), nunca o mide. Dentro de um terminal (entrada é um terminal, sem `--gui`), é o sudo de sempre, com a pergunta no terminal. Sai com o código do programa.
- **O que o programa root recebe:** só `DISPLAY` e `XAUTHORITY` (ou o `~/.Xauthority` do usuário, se existir), o idioma (`LANG`, `LANGUAGE`, `LC_*`), `GDK_BACKEND=x11`, `QT_QPA_PLATFORM=xcb` e `NO_AT_BRIDGE=1`, passados pelo `sudo -A -- /usr/bin/env K=V... programa` (funciona com o `env_reset` padrão e a regra `%sudo ALL=(ALL:ALL) ALL`). Ficam de fora `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR` e `DBUS_SESSION_BUS_ADDRESS`: o app root abre pelo X11 (XWayland do mide), não cria arquivos de root na pasta de execução do usuário e não alcança a sessão D-Bus dele. Se o sudoers só deixa rodar o próprio programa (recusa o `/usr/bin/env`), há uma segunda tentativa com `--preserve-env=LISTA`.
- **Tela X11 para o root:** o XWayland do mide não usa Xauthority; o `mide-sudo` libera a tela para o root com `xhost +si:localuser:root` só enquanto o programa roda (se ainda não estava liberada) e desfaz no fim.
- **Quem pede:** o nome mostrado na janela vem do `--name`, senão do app aberto pelo launcher, pela busca ou pela dock (agora eles passam `MIDE_APP_NAME` e, quando há, `MIDE_APP_ICON` ao app aberto, `apps::launch_env`), senão do nome do programa.
- **Erros:** três senhas erradas ("Senha incorreta") ou usuário sem permissão de sudo viram um aviso nas notificações; cancelar sai com 1, sem aviso. As mensagens do sudo são lidas em inglês (o sudo roda com `LANGUAGE=en`; o programa recebe o `LANGUAGE` do usuário).
- **`mide-askpass` (programa novo):** a janela, no mide-ui: cadeado desenhado pelo mide (com o ícone do app no canto, quando há), título "Digite sua senha", "XAMPP quer fazer alterações no sistema.", "Digite a senha de fabio para permitir.", o comando em texto pequeno, o campo de senha (bolinhas, sem copiar) e Cancelar/OK; Enter confirma, Esc ou fechar a janela cancelam. Senha recusada: "Senha incorreta. Tente de novo." em vermelho, o campo com a borda vermelha e o conteúdo balançando. A janela (`app_id` `mide-auth`) abre no meio da tela, por cima e com o foco (o compositor centraliza como o seletor de arquivos). O sudo chama o askpass de novo a cada tentativa: a contagem fica num arquivo 0600 em `XDG_RUNTIME_DIR` criado pelo `mide-sudo` (apagado no fim; sobras de um `mide-sudo` encerrado à força são apagadas na próxima vez).
- **`mide-polkit-agent` (programa novo):** agente de autenticação do polkit da sessão (`org.freedesktop.PolicyKit1.AuthenticationAgent`, só zbus, sem a libpolkit-agent), para o `pkexec`, o PackageKit e os apps que pedem permissão. Registra-se para a sessão de login (pelo logind/elogind, ou `XDG_SESSION_ID`); a cada `BeginAuthentication` escolhe o usuário (o próprio, inclusive quando o polkit manda o grupo `sudo`), abre a janela (`mide-askpass --agent`, que fica aberta entre as tentativas) e entrega a senha ao `polkit-agent-helper-1` (setuid de root, conferido) por pipe; três erros respondem `Failed`, cancelar (na janela ou pelo `CancelAuthentication`) responde `Cancelled`. Um pedido por vez. Iniciado pelo compositor só na sessão do mide (num mide em janela dentro do Cinnamon, o agente do Cinnamon continua) e reiniciado pelo `mide-ctl restart shell`.
- **A senha:** passa só por pipes (janela → sudo ou janela → agente → helper), nunca por argumento, variável de ambiente, log ou arquivo; o askpass não gera dump de memória (`PR_SET_DUMPABLE`) e as cópias da senha nos programas do mide são apagadas (`elevate::wipe`).
- **mide-ui:** `ui.password_field` (campo de senha com a cara dos campos do tema, borda vermelha no erro), `ui.error_note` (texto pequeno em vermelho) e `ui.dialog_buttons` (botões de diálogo à direita, o último é o principal; o `ui.alert` passou a usar).
- **Código:** regras sem interface em `src/platform/elevate.rs` (ambiente do root, linha do sudo, erros do sudo, estado das tentativas, linhas do helper do polkit, escolha da identidade, protocolo da janela com o agente).
- **Revisão de segurança (2026-10-23):** o agente do polkit só atende o próprio polkit (pedido ou cancelamento de outro processo é recusado); o idioma passado ao root tem o mesmo filtro do sudo (nada de caminhos), a tela só `:N` e o Xauthority só com caminho absoluto; a senha não deixa cópias em buffers que não são apagados (leitura e escrita direto nos pipes, campos com espaço reservado) e nem o tamanho dela vai para o log; o agente também não gera dump de memória; o cancelamento não manda sinal a processos já encerrados; a tela X11 liberada para o root é dividida entre vários `mide-sudo` abertos (só o último fecha; a sobra de um encerrado à força é recolhida pelo próximo), e encerrar o `mide-sudo` (TERM, Ctrl+C, terminal fechado) fecha a janela de senha e desfaz a liberação; forçar o agente fora da sessão só vale em desenvolvimento. Riscos que ficam documentados no `INSTALATION.md`.
- **Fica para depois:** marca do compositor na janela de senha (para diferenciar de uma imitação), `--wayland` no `mide-sudo` (app root no Wayland com uma pasta de execução própria), ligar a janela do polkit à janela do app que pediu.

## Programas com duplo clique: .desktop, AppImage, executáveis e scripts (E8)

- **No Arquivos e na área de trabalho** (duplo clique, Enter e "Abrir"): um atalho `.desktop` abre o app que descreve (comando do `Exec` separado pelas regras da especificação, com aspas e sem os códigos `%f`/`%U`; `Path=` como pasta; `Terminal=true` abre no Terminal do mide; `TryExec` que não existe avisa "não está instalado"; `Type=Link` abre o endereço). AppImages, executáveis (ELF) e scripts (`#!`, ou `.sh` sem `#!`, rodado pelo `sh`) rodam com a pasta deles como pasta de trabalho. Documentos continuam abrindo no app padrão.
- **Nome e ícone do app:** o atalho aparece com o `Name` e o `Icon` dele no lugar do nome do arquivo, nos ícones e na lista do Arquivos e na área de trabalho (ícone por nome do tema ou por caminho de arquivo). Um atalho baixado (em Downloads ou com a marca do navegador) ainda não confiado continua com o nome do arquivo: um `.desktop` baixado podia se passar por "foto.jpg".
- **Confiança:** pergunta antes de rodar o que veio da internet (atributo `user.xdg.origin.url`, gravado pelos navegadores, com o site no texto; ou estar em Downloads) ou não está marcado como executável: "Abrir "<nome>"? Este programa veio de <origem>; abra só se confiar.", com Cancelar e Abrir. Abrir marca como executável (chmod +x para quem pode ler) e guarda a confiança num registro do mide (`$XDG_DATA_HOME/mide/programas-confiaveis`, com tamanho e data do arquivo): se o arquivo muda (outra versão com o mesmo nome), pergunta de novo. Atalhos instalados nas pastas de apps (`applications/`) são confiáveis. Scripts de texto sempre perguntam: Cancelar, Abrir no editor ou Executar. O Enter ou o clique que abre o diálogo não conta como resposta.
- **Código:** `src/applications/programs.rs` (tipo do programa, leitura do atalho, separação do `Exec`, origem, registro de confiança, comando e o diálogo `Prompt` que os dois apps usam); o Arquivos e a área de trabalho só chamam `programs::open` e desenham o `Prompt`. O tipo "AppImage" na lista virou "Programa (AppImage)".
- **Fica para depois:** "Executar no Terminal" para scripts; o E9 (Instalar AppImage arrastando) usa o mesmo módulo.

## Instalar AppImage arrastando, no estilo do Mac (E9)

- **Duplo clique num AppImage** (Arquivos e área de trabalho) fora da pasta de apps: o diálogo do E8 passa a ser "Instalar ou abrir "<arquivo>"?" com Cancelar, Instalar e Abrir (Enter abre, como antes). O aviso de origem (internet, sem permissão) continua no texto quando vale. Instalar também é confiar (marca como executável e guarda no registro) e abre o instalador. Um AppImage já na pasta de apps abre direto.
- **Instalador `mide-install`** (app do mide-ui; o E6 vai reaproveitar a janela para .deb/.rpm): título "Instalar <app>", versão, tipo e tamanho; um palco com o ícone do app à esquerda, uma seta e a pasta Aplicativos à direita, os nomes embaixo, nas cores do tema (claro/escuro). Arrastar o ícone (ele segue o ponteiro, o lugar dele fica apagado e a pasta acende em azul) e soltar na pasta instala; soltar fora não faz nada. O botão Instalar (Enter) faz o mesmo. Progresso na própria janela ("Instalando… 45%", barra na cor de destaque); no fim, "foi instalado em Aplicativos e já aparece no launcher e na busca", com Fechar e Abrir (roda o app instalado). Se o mesmo app já está instalado: "<app> 1.0 já está em Aplicativos. Arraste para substituir pela versão 2.0." e o botão vira Substituir. Aberto direto num AppImage baixado ainda não confiado, pergunta antes (ler o que tem dentro roda o AppImage). `mide-install --remove <atalho>` pergunta "Mover "<app>" para a Lixeira?".
- **Pasta de apps (decisão):** `~/Aplicativos`, visível como o "Aplicativos" do Mac, com o nome no idioma ("Aplicativos", "Aplicaciones", "Applications"); se só existe `~/Applications` (de outro instalador, como o AppImageLauncher), usa ela.
- **O que vem de dentro:** o `.desktop` e o ícone (o citado no `.desktop`, SVG antes de PNG, senão o `.DirIcon`), extraídos pelo próprio AppImage (`--appimage-extract '<padrão>'`, tipos 1 e 2) numa pasta temporária, com limite de 30 s, sem aceitar links que saem da pasta extraída. Sem nada extraído, nome e versão vêm do nome do arquivo ("Krita-5.2.2-x86_64.AppImage" → "Krita", 5.2.2) e o ícone é o genérico.
- **Instalação:** cópia para a pasta de apps por um temporário escondido (troca só no fim, executável 0755), ícone em `$XDG_DATA_HOME/mide/appimage-icons/<id>.png|svg`, atalho `$XDG_DATA_HOME/applications/mide-appimage-<id>.desktop` feito do `.desktop` de dentro (traduções, categorias, tipos de arquivo, ações), com o `Exec` (também das ações) apontando para o AppImage instalado, `Icon` para o ícone copiado, sem `TryExec`/`DBusActivatable`/`NoDisplay`/`OnlyShowIn`, e as marcas `X-Mide-AppImage=<caminho>` e `X-AppImage-Version`. O id é o nome do `.desktop` de dentro: outra versão do mesmo app substitui a instalada (o arquivo antigo vai para a Lixeira se o nome mudou); outro app com o mesmo nome ganha "Nome (1).AppImage". O launcher e a busca já leem os apps a cada vez que abrem, então o app aparece sem recarregar nada.
- **Remover:** no launcher, clique direito num app instalado pelo mide abre um menu com "Mover para a Lixeira" (em vermelho; Esc ou clique fora fecham); escolher abre a confirmação do `mide-install --remove` e fecha o launcher; confirmar põe o AppImage na Lixeira e apaga o atalho e o ícone. Apps do sistema não ganham esse menu.
- **Também:** `ui.dialog_buttons` e `ui.alert` medem a linha de botões com o espaçamento real (10): com três botões o último saía cortado na borda do diálogo. `places::mide_program` acha um programa do mide ao lado do atual. `data/applications/mide-install.desktop` (sem aparecer no launcher) para o "Abrir com".
- **Código:** `src/applications/appimage.rs` (pasta de apps, nome pelo arquivo, leitura do AppImage, atalho gerado, instalar, remover), `src/bin/mide-install.rs`, `src/applications/programs.rs` (Instalar no diálogo), `src/bin/mide-launcher.rs` (menu).
- **Revisão de segurança (2026-10-23):** um atalho `.desktop` fora das pastas de apps só roda e só mostra o nome e o ícone do app depois de confiado (mesmo executável: num pendrive ou num zip extraído todo arquivo tem a permissão); programas num pendrive ou em outro disco perguntam antes; um arquivo com nome de documento ou de biblioteca (`foto.jpg`, `libx.so`, `.o`) e um ELF que não é programa (biblioteca, objeto) abrem como documento, nunca rodam; um FIFO ou um arquivo enorme com nome `.desktop` não trava a janela; o Enter não confirma o diálogo de algo baixado nem de um script (só o clique), e nos outros não vale logo que o diálogo aparece nem com a tecla segurada; o nome do AppImage instalado e o `Exec` do atalho não levam nada que o shell interprete; o instalador extrai numa pasta só do usuário no cache dele, mata o grupo inteiro no limite de tempo e não roda um AppImage sem a marca (tipo 0); a pasta de apps fica gravada na primeira instalação (trocar o idioma não "desinstala" nada); remover só manda para a Lixeira um AppImage da pasta de apps.
- **Fica para depois:** ler o squashfs (gzip/zstd) sem rodar o AppImage; atualização pelo zsync/AppImageUpdate; os .tar.gz comuns do E6 na mesma pasta; animação do ícone voltando quando é solto fora da pasta; o instalador nascer no meio da tela.

## Arquivos mais perto do Finder (B26, primeira parte)

- **Seleção por retângulo:** apertar no vazio e arrastar escolhe tudo o que o retângulo toca (Ctrl ou Shift somam à seleção de antes); o retângulo é desenhado na cor de destaque.
- **Zoom dos ícones:** Ctrl+roda, Ctrl + / − / 0 e o controle deslizante na barra de status, de 32 a 256 pontos, lembrado por pasta junto com a visualização (`files-view.toml` ganhou `columns` e `icon_size`).
- **Miniaturas de verdade** (`mide::thumbnails`): imagens; arquivos de texto viram uma folha com as primeiras linhas (como os ícones do Finder); PDF, vídeo, fontes, WebP, AppImage e o que mais houver gerador no sistema (`/usr/share/thumbnailers`), com cache em `~/.cache/mide/thumbnails`. Só os itens à vista são pedidos, em duas linhas de execução.
- **Visualização em colunas:** uma coluna por pasta do caminho até o item escolhido; ← e → andam entre as colunas.
- **Painel de prévia** (botão na barra de ferramentas): miniatura grande, nome, tipo, tamanho e as informações do item.
- **Visualização Rápida** (Espaço): o item grande no meio da janela; as setas trocam de item; Esc ou Espaço fecham.
- **Rodapé do Finder:** barra de caminho clicável (Computador › … › item) e barra de status com itens, escolhidos e espaço livre.
- **mide-ui:** `path_bar`, `status_bar`, `mini_slider`, `image_centered`, `page_sized`, `scroll_area_padded` e `take_scroll`.
- **Regra forte no CONTEXT.md:** o visual de referência é o macOS Tahoe.

## Arrastar arquivos entre apps (B26, 2026-10-24)
- **Arquivos → outros apps:** arrastar itens para fora da janela vira um arrasto do Wayland com a lista de arquivos (`text/uri-list`): soltar num site no navegador (WhatsApp Web, Telegram Web), no Telegram, no Nautilus ou em outra janela do Arquivos entrega os arquivos (cópia). O ícone que segue o ponteiro é a miniatura do primeiro item, com um selo vermelho com a contagem quando são vários.
- **Outros apps → Arquivos:** arquivos soltos na janela vão para a pasta sob o ponteiro (destacada) ou para a pasta aberta; de outro app, copia; voltando do próprio Arquivos, move (com Ctrl, copia).
- **mide-ui:** `ui.start_drag(caminhos, ícone)`, `input().drop_hover`, `input().dropped` e `input().drag_ended`, valendo para qualquer app; `mide::kit::parse_uri_list` e `mide::thumbnails::file_uri`.
- **Compositor:** desenha o ícone do arrasto junto do ponteiro (com o deslocamento pedido pelo app), na frente de tudo e fora das capturas de tela.

## Janela no estilo do Tahoe (D3, etapas 2 e 4, 2026-10-24)
- **Janela de conteúdo inteiro** (`Window::full_size_content`): o app do mide-ui abre sem a barra de título do compositor e com cantos de 24; os três botões da janela são desenhados pelo próprio app (cinza sem foco, com ×, − e + ao passar o ponteiro sobre o grupo). Arrastar o vazio da barra de ferramentas ou da barra lateral move a janela; duplo clique maximiza e restaura. Apps de terceiros continuam com a barra do mide, agora com cantos de 16.
- **Barra lateral flutuante:** painel de vidro solto 8 pontos da borda, raio 16, com os botões da janela dentro, títulos de seção pequenos, linhas de 28, seleção em pílula cinza e ícones na cor de destaque (nas Configurações, com os quadradinhos coloridos, a pílula é azul).
- **Barra de ferramentas do Tahoe:** sem fundo e sem linha; botões agrupados em cápsulas (`ui.toolbar_buttons`, com o escolhido marcado por uma pílula), título à esquerda que encolhe com reticências (`ui.toolbar_title`) e busca em cápsula com lupa e ✕ (`ui.search_field`). Os grupos ficam presos à direita.
- **Arquivos** é o primeiro app no visual novo.
- Compositor: `window_style app:<app_id> radius=N` no canal de controle (cantos por app).

## Controles e menus do Tahoe (D3, etapas 3, 5 e 7, 2026-10-24)
- **Botões em cápsula** em todos os apps (`button`, `primary_button`) e estilos novos com `ui.button_styled`: principal (azul), comum, só texto, vidro e apagar (vermelho), com brilho de borda nos cheios.
- **Interruptor e deslizante** com o botão branco do Tahoe, que estica enquanto é apertado ou arrastado; trilho do deslizante mais fino.
- **Controles novos:** segmentado com a pílula deslizando até a opção (com interruptor em Efeitos → Transições), caixa de seleção, botão de opção, passo (▲▼), barra de progresso (com andamento ou indeterminada), selo vermelho e bolinhas de etiqueta nas cores do Finder.
- **Menus:** cantos de 12, sem a setinha, destaque em pílula de 8, contorno fino; itens com símbolo à esquerda e atalho à direita, item marcado (✓) e a linha das etiquetas coloridas (para o Finder). As posições das linhas não mudaram.
- **Diálogos** com cantos de 20.
- **Galeria** (`cargo run --example mide-ui-demo`): janela do Tahoe com uma página para botões, controles e indicadores.

## Configurações no visual do Tahoe (D3, etapa 8, 2026-10-24)
- As Configurações viraram janela de conteúdo inteiro, como os Ajustes do Sistema: barra lateral flutuante de vidro com os botões da janela, busca em cápsula e cada seção com um símbolo branco no quadradinho colorido; a faixa do título da página arrasta a janela. O conteúdo das páginas ficou no mesmo lugar.
- Corrigido junto: os ícones da barra lateral das Configurações não apareciam (os nomes coloridos só têm tamanhos de contorno no tema do mide, recusados desde o B24); agora são símbolos.

## Abas, dica, popover e seleção do Tahoe (D3, 2026-10-24)
- **Barra de abas** (`ui.tab_bar`): abas de largura igual numa faixa em cápsula, a escolhida em destaque, × ao passar o ponteiro e + no fim (para as abas do Finder).
- **Dica** (`ui.tooltip`): cápsula pequena embaixo do componente depois de o ponteiro parar 0,8 s.
- **Popover** (`ui.popover`): painel de vidro com ponta, preso a um botão; fecha com clique fora ou Esc. `ui.to_window` converte o retângulo de uma área que rola para a janela.
- **Seleção** das listas, da árvore e da grade em pílula de cantos 8, cinza quando a janela perde o foco, como no Mac.
- Tudo na galeria `mide-ui-demo` (página Indicadores).

## Ajustes pedidos depois do primeiro teste do Tahoe (2026-10-24)
- Botões da janela: o símbolo (×, −, +) aparece só no botão sob o ponteiro.
- Rodapé do Arquivos: barra de caminho e de status coladas, com uma linha só em cima e o conteúdo centralizado na altura.
- Configurações: símbolos no meio dos quadradinhos coloridos e barra de rolagem na barra lateral quando ela não cabe.
- Cartões: o destaque de uma linha vai de borda a borda do cartão e encosta nas linhas divisórias (o conteúdo do cartão é recortado nos cantos arredondados).
- Colunas do Finder: largura que se ajusta para caber colunas inteiras (mínimo 200), a vista desliza (animada, com interruptor em Efeitos → Transições) até a última: a pasta clicada fica no meio, a de cima à esquerda e o conteúdo à direita; Shift+roda rola para os lados. `ui.clip` no mide-ui (desenho recortado num retângulo).
- Arrasto dentro do Arquivos: a miniatura dos itens (com o selo de contagem) segue o ponteiro em qualquer visualização.
- Sombra das janelas menor e desenhada logo atrás de cada janela: cai também sobre as janelas de baixo.

## Finder e janelas do Mac, segunda leva (2026-10-24)
- **Enter renomeia no lugar** (como no Finder): o nome vira um campo com só o nome escolhido (sem a extensão); Enter confirma, Esc cancela, clicar fora confirma. Abrir: ⌘O/Ctrl+O ou ⌘↓/Ctrl+↓; ⌘↑/Ctrl+↑ sobe para a pasta de cima. `ui.focus_next_input_selecting` no mide-ui.
- **Seleção de ícone como no Finder:** fundo cinza arredondado atrás do ícone e o nome em cápsula azul (na área de trabalho continua o vidro).
- **Ícone de arquivo de texto como no Mac:** folha com a orelha dobrada, as primeiras linhas do conteúdo e a extensão do arquivo (TXT, MD, JS…) grande e em cinza por cima.
- **Etiquetas coloridas:** linha das sete cores no menu de contexto (marca/desmarca em todos os escolhidos) e bolinhas no canto do ícone ou no fim do nome. Gravadas no próprio arquivo (`user.xdg.tags`, o padrão do Linux, o mesmo do Dolphin), sem perder etiquetas de outros programas.
- **Janela Informações (⌘I)**, uma por item (`mide-files --info`, `mide::files_info`): ícone, nome, tamanho e data; etiquetas clicáveis; seções que abrem e fecham: Geral (tipo, tamanho em bytes e no disco, onde, com "Copiar como nome do caminho" no clique direito, criado, modificado), Mais informações (último acesso, dimensões de imagens, tipo MIME), Nome e extensão (renomeia), Comentários (`user.xdg.comment`), Abrir com (com "Alterar todos…"), Prévia e Compartilhamento e permissões (dono, grupo e todos, editáveis). `ui.key_value` e `ui.tag_toggle` no mide-ui.
- **Sobre este computador** refeito no mide-ui como o do Mac: janela em pé e de vidro, só com o fechar ativo, desenho próprio do computador (monitor ou notebook, pelo tipo de gabinete), nome do modelo, fabricante, tipo e ano, especificações que quebram a linha (processador, gráficos, memória arredondada como a do pente, disco de inicialização, nome do computador, sistema) e "Mais informações…" (Configurações → Sobre). `ui.window_close_only`, `ui.centered_title`, `ui.centered_note`, `ui.space_x`.
- **Miniatura da captura (⇧⌘4) arrastável:** arrastar para a esquerda, para cima ou para baixo leva o arquivo para outro app (Telegram, WhatsApp, uma janela); para a direita continua descartando.

## Janela de tamanho fixo e ajustes finos (2026-10-24)
- **Regra do componente de janela (mide-ui):** `Window::fixed_size()` deixa a janela sem redimensionar; os botões de minimizar e maximizar ficam cinza e sem ação (só o fechar funciona), e o duplo clique não maximiza. O "Sobre este computador" usa isso.
- **Compositor respeita os limites de tamanho do app** (`set_min_size`/`set_max_size`): janela com mínimo igual ao máximo não redimensiona pela borda nem maximiza; nas outras, o redimensionamento fica dentro dos limites.
- **Ícone de texto:** a sombra segue o formato da folha (a sombra retangular aparecia no canto como uma segunda orelha).
- **Configurações:** símbolos de 16 no centro exato dos quadradinhos de 22.

## Dock do Tahoe: escura, clique e ampliação (2026-10-24)
- **Variante escura:** com Configurações → Aparência em escuro, a dock ganha um véu grafite sobre o vidro, separadores e pontos de app aberto claros (muda na hora).
- **Clique visível:** o ícone apertado escurece até soltar, como no Mac.
- **Ampliação** (Configurações → Dock → Ampliação e Tamanho da ampliação, 56–128; desligada por padrão, como no Mac): os ícones perto do ponteiro crescem numa curva suave, os vizinhos se afastam e a faixa de vidro cresce junto; entra e sai animada (com o interruptor de Animações). Os ícones ampliados são carregados no tamanho grande (nítidos), numa camada própria acima da dock que não recebe cliques; os cliques seguem as posições ampliadas.

## Agitar o ponteiro para localizá-lo (2026-10-24)
- Como no Mac: quatro vaivéns rápidos do mouse (de pelo menos 30 pontos, em 0,7 s) fazem o cursor crescer até 4 vezes, com animação de crescer (180 ms), segurar enquanto agita (+0,5 s) e voltar (320 ms). A imagem vem do tema de cursores no tamanho mais próximo (nítida) e, enquanto cresce, a cena desenha o cursor no lugar do plano de cursor da placa. Interruptor em Configurações → Efeitos ("Agitar o ponteiro para localizá-lo", `[effects] shake_cursor`). Módulo `src/compositor/shake.rs`, com testes.

## Calculadora no visual do Tahoe (D3, etapa 8, 2026-10-24)
- Janela de conteúdo inteiro (cantos de 24) com os botões da janela por cima do visor (o alto do visor arrasta a janela), fundo grafite, teclas redondas: números em cinza escuro, funções em cinza mais claro com texto branco e operações em laranja; disposição do Tahoe na Básica: ⌫ AC % ÷ em cima e ± 0 , = embaixo (o ⌫ do visor fica só no Programador e no conversor); a conta em andamento em cinza logo acima do número; sinais das operações maiores. Tamanho padrão da Básica 300x490.

## Editor de Capturas como a Marcação do Mac (2026-10-24)

- Pedido do usuário: o traço feito com a caneta vira forma editável (como no Mac), com alças de seleção e de tamanho, seletor e as ferramentas da Marcação.
- **Formas editáveis (`src/documents/annotate.rs`):** desenho livre, linha, seta, retângulo, retângulo arredondado, oval, triângulo, estrela, balão de fala e texto. Cada forma guarda borda, preenchimento, espessura, tracejado e texto, e fica editável até salvar ou copiar (só então entra nos pixels). O reconhecimento do esboço simplifica o traço e decide entre linha, seta, retângulo, triângulo e oval.
- **Ferramentas:** Selecionar (V), Esboço (S, o traço vira forma e já fica escolhido), Desenho (D, traço livre), Formas (menu com as oito) e Texto (T: clique e digite). Com a forma escolhida: arrastar move, as alças redimensionam (numa linha ou seta, as pontas), Delete apaga, setas andam 1 pixel, Esc tira a escolha.
- **Estilo:** popovers de Estilo do traço (cinco espessuras, tracejado), Cor da borda, Preenchimento (ou nenhum) e Estilo do texto (tamanho). Valem para a próxima forma e para a escolhida.
- **Mais:** girar para a esquerda e a direita, recortar, desfazer e refazer de tudo (`doc.rs` guarda o estado inteiro: imagem, formas e recorte), Copiar e Salvar na barra. A janela é de conteúdo inteiro (Tahoe), e o menu Ferramentas tem tudo isso.
- **mide-ui:** `Ui::last_rect()` dá o retângulo do último componente (âncora de popovers), e `Text::draw_px` desenha texto em pixels do canvas.

## Calculadora: correções do visual do Tahoe (2026-10-24)

- **Fechava ao trocar de modo:** no primeiro quadro depois da troca, a janela ainda tem o tamanho do modo anterior, as teclas ficavam mais estreitas que o mínimo e o `clamp` do tamanho caía (mínimo maior que o máximo). Agora o tamanho das teclas aceita a janela pequena até o compositor mudar o tamanho.
- **Luzes por cima do conteúdo:** o visor ganhou uma faixa de cima (`TITLE_H`, 36 pontos) para os botões da janela. As bases e os bits do Programador, as linhas do conversor, Rad/M, a pilha do RPN e a conta pequena ficam abaixo dela. O Programador ficou 40 pontos mais alto.
- **Luzes duplicadas nas Notas:** a barra lateral do Tahoe já desenha os botões da janela. O mide-ui agora desenha as luzes uma vez por quadro (o segundo pedido no mesmo quadro é ignorado).

## Esboço: reconhecimento mais tolerante (2026-10-24)

- Pedido do usuário: o quadrado convertia bem, o círculo às vezes falhava e a seta era muito difícil.
- **Reto:** passa a ser medido pelo desvio máximo da reta. Antes era o comprimento do caminho, que cresce com o tremor da mão e recusava quase toda seta.
- **Seta:** a haste reta até a ponta e a cabeça perto dela, saindo para o lado (uma asa basta). Também em dois traços: uma linha e, logo depois, a cabeça perto de uma ponta transformam a linha em seta.
- **Formas fechadas:** contam como fechadas também quando o traço dá a volta e passa do começo, ou deixa uma fresta pequena. A forma é escolhida pela parte da caixa que o traço cobre (retângulo ≈ 1, oval ≈ 0,79, triângulo ≈ 0,5). Estrela nova (8 a 12 pontas alternando longe e perto do centro).
- O aviso do editor ("Imagem copiada…") ganhou recuo à esquerda.

## Editor de Texto no Tahoe e menus pelo processo da janela (2026-10-24)

- **Editor de Texto (`mide-text`), como o TextEdit:**
  - janela de conteúdo inteiro, com as luzes e o nome do documento ("— Editado") na barra de ferramentas;
  - cápsulas de Abrir/Salvar e de Buscar à direita;
  - barra de busca com campos em cápsula, anterior/próxima numa cápsula, Substituir, Tudo e OK;
  - rodapé com linha, coluna e o total de linhas.
- **Menus do app na barra:** o `list` do compositor manda o processo (PID) de cada janela, como quarto campo. A barra prefere os menus registrados por esse processo. Antes valia o registro mais novo com o mesmo nome, e com dois processos do mesmo app (o Terminal comum e o de atalho, F12) a barra podia mostrar os menus genéricos ou os do outro processo. Pedido do usuário: o Terminal mostrava Arquivo/Editar/Janela e não dava para abrir as Preferências.

## Correções: menu do app depois de trocar os menus e clique que maximizava (2026-10-24)

- **Menu vazio:** os números dos itens dos menus publicados pelo mide-ui dependem da posição. Ao trocar de modo, a Calculadora muda os menus, o "Editar" ganha outro número e a barra abria um menu vazio. Agora a barra relê a raiz ao abrir um menu e o acha pelo título. Os títulos do app em foco também são relidos a cada volta da barra, então menus que entram ou saem aparecem sem trocar de janela.
- **Janela maximizava com um clique (Notas):** a área de arrastar da barra lateral e a da Calculadora se sobrepunham, e o mesmo clique contava duas vezes, como duplo clique. Agora o mide-ui trata um clique de arrastar por quadro.

## Tema claro/escuro sem esperar o ponteiro (2026-10-24)

- A barra superior só relia as cores ao se redesenhar por outro motivo (o ponteiro passando). Agora ela confere o tema a cada volta (450 ms; o arquivo só é lido quando muda) e se redesenha sozinha, com o menu aberto junto. Os apps do mide-ui (a cada segundo) e a dock já faziam isso; conferido por captura com a troca feita no meio do cenário.

## Editor de Texto completo, etapa 1a: núcleo do texto formatado (2026-10-24)

- `src/documents/richtext/` (biblioteca, com testes):
  - `mod.rs`: documento em parágrafos com trechos de estilo (fonte, tamanho, negrito, itálico, sublinhado, tachado, cor, realce, sobrescrito/subscrito, link) e estilo de parágrafo (alinhamento, recuos, entrelinha, espaços, listas, nome do estilo, quebra de página antes), imagens num parágrafo delas e a página (tamanho, margens, cabeçalho, rodapé e numeração com "mostrar a partir da página N", como a ABNT pede). Edição: digitar, Enter, apagar intervalos entre parágrafos, aplicar estilo de texto e de parágrafo, palavras (Ctrl+setas, duplo clique), copiar e colar com formatação (`fragment`/`insert_fragment`) e contagem de palavras.
  - `layout.rs`: o cosmic-text dá forma às letras; a quebra em linhas (palavra a palavra, recuo da primeira linha, tabulações de meia polegada, justificado, centralizado, à direita), os marcadores de lista e a paginação são daqui, com cache por parágrafo (digitar num livro só refaz o parágrafo mexido). Fontes de métricas iguais para as que faltam no Linux (Times New Roman → Liberation Serif/Tinos, Arial → Liberation Sans/Arimo, Calibri → Carlito...).
  - `render.rs`: desenho de uma página em qualquer escala (seleção, realce, letras, sublinhado, tachado, imagens, marcadores, cursor, cabeçalho, rodapé e número da página).
  - `rtf.rs`: ler e gravar RTF (o formato do TextEdit e do WordPad), escrito aqui, com imagens PNG/JPEG, papel e margens; lê o RTF do TextEdit (conferido num teste).
- Falta a tela nova do Editor de Texto usando esse núcleo (etapa 1b).

## Editor de Texto completo, etapa 1b: tela do modo formatado (2026-10-24)

- **Modo formatado (`src/bin/mide-text/rich.rs`):** documento novo e arquivos .rtf abrem formatados (como no TextEdit); .txt e código continuam no modo de texto simples. Formatar → Converter em texto simples/formatado (Ctrl+Shift+T).
- **Na tela:** páginas A4 (100% = 96 pontos de tela por polegada, como no Word) com sombra, rolagem, zoom (Ctrl+roda, Ctrl+=/−/0), cursor piscando, seleção com o mouse (arrastar, duplo clique na palavra, triplo no parágrafo, Shift+clique) e rodapé com página, palavras, caracteres e zoom.
- **Teclado:** digitação, Enter, Shift+Enter (quebra de linha), Ctrl+Enter (quebra de página), Backspace/Delete (com Ctrl, palavra), setas (Ctrl: palavra; Shift: seleção), Home/End (Ctrl: documento), PageUp/Down, Tab (nas listas, desce de nível), desfazer/refazer, recortar/copiar/colar (com a formatação dentro do editor), Ctrl+B/I/U, Ctrl+L/E/R/J (alinhamento), Ctrl+Shift+./, (tamanho).
- **Barra de formatação do TextEdit (Tahoe):** estilo de parágrafo (Corpo, Título, Título 1–3, Citação no padrão ABNT, Legenda, Referência), família da fonte (com busca), tamanho, cor do texto, realce, B/I/U/S, alinhamento, entrelinha e espaço depois, listas (marcadores, travessões, números, letras) e inserir imagem (PNG/JPEG).
- **Menus:** Arquivo, Editar, Formatar (Fonte, Texto, Lista, imagem, quebra de página, Configurar página, Aplicar normas ABNT), Visualizar (zoom).
- **Configurar página (Ctrl+Shift+P):** A4/Carta, retrato/paisagem, margens em cm, cabeçalho, rodapé e numeração (posição e "a partir da página N").
- **Aplicar normas ABNT:** A4, margens 3/2/2/3 cm, Times New Roman ou Arial 12, entrelinha 1,5, recuo de 1,25 cm, justificado, citações com 4 cm e letra 10, números no canto de cima a partir da página escolhida.
- **mide-ui:** `fixed_label` e `form_row` (formulário com rótulos alinhados); `Text::font_system`, `draw_glyph` e `families`.
- **Teste:** o `type` dos cenários digita frases inteiras (espaços e maiúsculas).
- **Falta:** DOCX, ODT, PDF e imprimir (etapa 2); buscar e substituir no modo formatado; régua; tabelas; sumário e notas de rodapé.

## Menus dos apps que sumiam (2026-10-24)

- Causa: os cenários de teste rodavam no D-Bus da sessão de verdade e a barra do teste tomava o registrar dos menus. Os testes agora usam um barramento próprio. A barra recupera o nome do registrar sozinha (conferência a cada 5 s), tenta de novo as leituras que falharam (depois de 3 s) e relê os títulos do app em foco a cada 1,5 s (antes, 450 ms).

## Editor de Texto, etapa 2a: PDF e imprimir (2026-10-24)

- **`src/documents/richtext/pdf.rs`, gravador de PDF próprio:** as letras saem nas posições do layout da tela (o que se vê é o que se imprime). Fontes TrueType e OpenType/CFF embutidas inteiras; as de coleções .ttc são separadas num arquivo próprio. Mapa para o Unicode, então copiar e buscar no leitor de PDF funciona (conferido com o `pdftotext`). Também cores, realce, sublinhado, tachado, itálico imitado, imagens (JPEG como veio, PNG com transparência), marcadores de lista, cabeçalho, rodapé, números de página e intervalo de páginas. Conteúdo compactado com o `flate2` (já vinha com o `zip`).
- **Imprimir (Ctrl+P, Arquivo → Imprimir…)**, como o do Mac: prévia da página com ‹ ›; destino "Salvar como PDF" ou uma impressora do CUPS (`lpstat`, a padrão primeiro); cópias, páginas (todas, a atual ou um intervalo) e frente e verso. Imprime mandando um PDF temporário ao `lp`. Sem impressora configurada, o diálogo avisa e oferece o PDF.
- **Arquivo → Exportar como PDF…**
- **mide-ui:** `columns` (duas colunas lado a lado, como o `NSStackView`).

## Editor de Texto, etapa 2b: DOCX e ODT (2026-10-24)

- **`src/documents/richtext/xml.rs`:** leitor e escritor de XML mínimos, próprios.
- **`src/documents/richtext/docx.rs` (Word):** ler e gravar. Estilos de parágrafo mapeados (Title, Heading1–3, Quote, Caption, Bibliography); fonte, tamanho, negrito, itálico, sublinhado, tachado, cor, realce, sobrescrito, subscrito; alinhamento, recuos, entrelinha, espaços, quebra de página; listas (`numbering.xml`); imagens (`wp:inline`); papel, margens, cabeçalho e rodapé com o campo PAGE. "Número a partir da página N" vira "primeira página diferente" no Word, e o N exato fica num `docVar` que o mide relê. A leitura entende estilos herdados (`basedOn`), a fonte do tema, links, campos e conteúdos (`sdt`); tabelas viram parágrafos por enquanto.
- **`src/documents/richtext/odt.rs` (LibreOffice):** o mesmo, com estilos automáticos, listas aninhadas, espaços seguidos (`text:s`), imagens em `Pictures/`, página e cabeçalho/rodapé na página mestra, e a altura do cabeçalho somada à margem (também no modo `dynamic-spacing` do LibreOffice).
- **Conferido com o LibreOffice nos dois sentidos:** ele abre os nossos .docx e .odt (convertidos para PDF, com o texto, as listas e o realce certos) e o mide lê o que ele grava (margens 3/2/2/3 cm, estilos, listas, cores).
- **No editor:** .docx, .odt e .rtf abrem formatados; salvar usa a extensão; documento novo sugere .docx. Configurações → Apps padrão ganhou "Documentos" (o Editor de Texto é o padrão da sessão se nada foi escolhido); o `.desktop` do editor declara os tipos.

## Editor de Texto, etapa 3: buscar e substituir no modo formatado (2026-10-24)

- Ctrl+F (e o botão da lupa, e Editar → Buscar e substituir…) abre a barra abaixo da de formatação. Busca em cápsula; anterior/próxima (também Ctrl+G e Ctrl+Shift+G); "Aa" para diferenciar maiúsculas (desligado por padrão); substituir e substituir tudo, mantendo a formatação do texto trocado. Desfazer volta a substituição inteira.

## Editor de Texto, etapa 4a: sumário (2026-10-24)

- Formatar → Inserir sumário: "SUMÁRIO" centralizado e uma linha por título (Título 1, 2 e 3, com recuo por nível, nível 1 em negrito), com pontilhado até o número da página na margem direita; o texto seguinte começa numa página nova. Formatar → Atualizar sumário refaz a lista. Os números são acertados depois de quebrar o documento (até duas passadas, porque o sumário pode mudar as páginas).
- Tabulação com pontilhado (`ParaStyle::leader`) na quebra de linhas, na tela, no PDF e nos formatos: RTF `\tqr\tldot`, DOCX `w:tabs` com `w:leader="dot"` (e os estilos TOC do Word lidos como sumário), ODT `style:tab-stops` com `style:leader-text`.
- Atalhos de título como no Word: Ctrl+Alt+1, 2 e 3; Ctrl+Alt+0 volta ao corpo.
- Teste de unidade do sumário (páginas 2 e 3 e o pontilhado até a margem).

## Editor de Texto, etapa 4b: notas de rodapé (2026-10-24)

- Formatar → Inserir nota de rodapé… (Ctrl+Alt+F, como no Word): diálogo com o texto da nota; o número sobrescrito entra no texto e a nota vai para o pé da mesma página, com o traço separador, em letra 10, entrelinha simples, preto e justificado (ABNT). Numeração automática na ordem do texto. Duplo clique no número edita ou remove a nota.
- Modelo: o caractere `NOTE` no texto, com `CharStyle::note` (id), e `Doc::notes`. A paginação reserva o espaço das notas no pé da página onde a referência cai (a linha passa para a página seguinte junto com a nota, se não couber).
- Na tela, no PDF (texto copiável) e nos formatos: RTF `\footnote` com `\chftn`; DOCX `footnotes.xml` com os separadores do Word; ODT `text:note`. Conferido com o LibreOffice (ele mostra as notas dos nossos .docx e .odt) e em testes de ida e volta.
- mide-ui: o Alt de cada atalho é guardado (`shortcut_alt`, `shortcut_plain`); atalhos com pontuação (Ctrl+=, Ctrl+−, Ctrl+Shift+.) passam a chegar aos apps. Os diálogos do editor devolvem o teclado ao texto ao fechar.

## Editor de Texto, etapa 4c: tabelas (2026-10-24)

- Tabela > Inserir tabela… (Ctrl+Alt+T): linhas e colunas. Cada célula é um documento pequeno (`Cell` com um `Doc`): escrever, formatar, listas, colar e desfazer funcionam dentro dela. Ao entrar numa célula, o editor troca o documento de fora pelo da célula (`Outer`); ao sair, a célula volta e a edição dela vira um passo de desfazer do documento.
- Tab/Shift+Tab andam entre as células (depois da última, uma linha nova); ↑/↓ na primeira/última linha passam para a célula de cima/de baixo; Esc ou um clique fora saem.
- Menu Tabela: inserir linha acima/abaixo, coluna à esquerda/direita, excluir linha, coluna ou tabela, mostrar bordas.
- Layout: colunas em pontos (encolhem juntas se não couberem), altura da linha da tabela pela célula mais alta, linhas da tabela não se partem entre páginas. Desenho na tela e no PDF (fundo, texto, bordas).
- Formatos: DOCX `w:tbl` (grade, larguras, bordas, `w:shd`, `gridSpan`), ODT `table:table` (colunas repetidas, células cobertas, bordas, fundo) e RTF como o Word (`\trowd`, `\cellx`, `\clcbpat`, `\intbl`, `\cell`, `\row`). Conferido com o LibreOffice (os nossos .docx e .odt com tabela) e em testes de ida e volta. Copiar ou converter em texto simples: Tab entre as células.

## Editor de Texto, etapa 4d: revisão ortográfica (2026-10-24)

- **`src/documents/spell.rs` (biblioteca, reaproveitável por outros apps):** verificador próprio que lê os dicionários do sistema no formato Hunspell (`/usr/share/hunspell/pt_BR.aff` e `.dic`, os mesmos do LibreOffice e do Firefox). Entende sufixos e prefixos com condições, prefixo com sufixo, sufixos em duas camadas (afixo com continuação), palavras proibidas, maiúsculas e palavras com hífen. Sugestões: trocas do dicionário (REP), letras parecidas (MAP: acentos), uma letra a mais, a menos, trocada ou de lugar, e duas palavras juntas. Palavras aprendidas em `~/.local/share/mide/spelling-words.txt`. O dicionário de português (312 mil palavras, 26 mil regras) carrega em 0,25 s, em segundo plano; conferido com palavras certas e erradas ("metodolojia" → "metodologia", "intrudução" → "introdução").
- **No editor:** ondulado vermelho nas palavras erradas (a que está sendo digitada só depois de terminar), com cache por parágrafo. Clique direito: sugestões, Aprender ortografia, Ignorar, e Recortar/Copiar/Colar. Editar → Verificar ortografia ao digitar liga e desliga. Idioma pelo `LANG` (reserva em pt_BR e en_US).

## Editor de Texto, etapa 4e: redimensionar imagens (2026-10-24)

- **Formatar → Tamanho da imagem…** permite alterar a largura em centímetros e manter a proporção ligada por padrão; ao desligá-la, largura e altura podem ser ajustadas separadamente.
- O diálogo começa com as dimensões atuais, dá foco ao campo de largura e rejeita valores inválidos. Aplicar é uma única operação de desfazer. O alinhamento já usa os comandos de parágrafo do editor.
- `Image::resize_to_width` atualiza o tamanho lógico sem recomprimir a imagem original; os gravadores de RTF, DOCX, ODT e PDF usam essas dimensões.
- Testes: proporção e rejeição de largura inválida no modelo; diálogo inicial carrega largura, altura e proporção. `cargo test --bin mide-text`.

## Editor de Texto, etapa 4f: rolagem isolada nos popovers (2026-10-24)

- Com um popover aberto, a página de trás não recebe roda nem cliques; as listas internas dos popovers de fonte e tamanho continuam roláveis. Isso também impede que escolher uma cor mova o cursor do documento.
- Causa: a página processava a entrada antes do popover desenhar seu conteúdo. O editor agora bloqueia a interação de fundo até o popover fechar.
- Verificado com `cargo test --bin mide-text` (5 testes).

## Editor de Texto, etapa 4g: face da fonte na barra (2026-10-24)

- A barra ganhou o seletor Regular, Bold, Italic e Bold Italic, sincronizado com os controles B/I. Em janelas estreitas, as opções ficam dentro do seletor de família para a barra não crescer para fora da tela.
- As quatro faces usam os campos negrito/itálico que já são salvos em RTF, DOCX e ODT.
- Testes: `cargo test --bin mide-text` (6 testes), incluindo os nomes apresentados para cada combinação.

## Editor de Texto, etapa 4h: paradas de tabulação na régua (2026-10-24)

- A régua agora mostra triângulos de tabulação além dos marcadores de recuo existentes. Clique na escala cria uma parada; arrastar move em passos de 0,25 cm; arrastar para fora da régua remove. As alterações entram no histórico de desfazer.
- `Tab` avança para a próxima parada personalizada do parágrafo; se não houver outra à frente, continua usando o intervalo padrão de 36 pt. A régua de uma célula de tabela mostra e altera as paradas daquela célula.
- As posições são lidas e gravadas em RTF, DOCX e ODT. Testes de layout e ida e volta nos três formatos passaram.
- RTF conserva tabulações alinhadas à direita separadas das paradas esquerdas; assim o líder pontilhado do sumário não vira marcador de régua.
- Os triângulos das paradas de tabulação **personalizadas** apontam para a direita, deitados; os três marcadores de recuo continuam verticais. **Atenção:** as paradas padrão (a cada 36 pt) ainda não têm triângulo na régua; é o pendente 3 da etapa 4i.

## Editor de Texto, etapa 4i: correções visuais e pendências (2026-10-24, feito pelo Copilot)

Feito e conferido em quadro de teste (visual, sem teste automatizado):
- **Folha por cima da barra de título e das cápsulas:** `ui.paint_text` pinta na janela inteira, sem recorte; ao rolar, a página (e a sombra) cobria a barra de título e a de formatação. Em `Rich::view` (`src/bin/mide-text/rich.rs`) o desenho das páginas agora guarda as faixas de pixels acima e abaixo da área do documento e as restaura no fim.
- **Clique/rolagem atravessando popovers:** `blocked` em `Rich::view` inclui `self.pop.is_some()`; com um popover aberto a página não recebe clique, seleção nem roda (as listas de Fonte e Tamanho rolam pelo `scroll_area` delas).
- **Triângulos de tabulação personalizada** deitados (ver 4h). Um patch ruim colocou esse desenho dentro de `format_bar`; já corrigido, `cargo test --bin mide-text` passa.

Ainda **não feito** (pedido do usuário em 2026-10-24, a próxima coisa a fazer):
0. **Atualização (mesma sessão, depois de comparar com o TextEdit):** os itens 1, 2 e 3 abaixo foram feitos e conferidos em quadro de teste (`/tmp/ed-shot*/frame.png`, 1366x768): ícone do Realce e da cor do texto desenhados à mão (sem o texto de reserva); campo `#RRGGBB` com amostra e botão Aplicar nos popovers de Cor do texto e Realce (`parse_hex_color`/`hex_color`, abre já com a cor atual); régua com 34 pt (números em cima, triângulos deitados embaixo), triângulos cinza nas paradas padrão (`default_tab_stops`) e azuis nas personalizadas, recuo direito para cima apontando para baixo como no Mac (o clique segue o desenho); barra de formatação com larguras pela janela (`bar_widths`) e lista dos popovers limitada ao espaço abaixo do botão (`popover_list_height`, é o que cortava a barra de rolagem). 9 testes de `cargo test --bin mide-text` passam.
   **Ainda aberto:** (a) na janela mínima (560 pt) a barra de formatação continua não cabendo: `bar_widths` só foi conferida em quadro a 1040 pt, e o teste de unidade cobre 920 pt ou mais; (b) o Aplicar do popover fica rente à borda direita; (c) arrastar os triângulos com o mouse e a cor `#RRGGBB` aplicada ao texto não foram exercitados (só vistos desenhados); (d) o desenho do recuo direito e das paradas padrão não tem teste, só quadro; (e) o usuário quer o visual do TextEdit: comparar de novo lado a lado; (f) `src/kit/chooser.rs` tem um aviso `pretty_dir` sem uso que não é desta sessão.

Lista original dos pendências:
1. **Ícone do Realce bugado:** o botão usa `toolbar_buttons` com texto de reserva `▌`, que é desenhado e, por cima, o retângulo colorido pintado em `format_bar`. Trocar o reserva por vazio e desenhar o ícone inteiro à mão (amostra do realce, ou quadriculado cinza sem realce). A letra `A` da cor do texto usa o mesmo mecanismo: conferir.
2. **Cor personalizada** nos popovers de Cor do texto e de Realce (`Pop::Color`, `Pop::Highlight`, em `Rich::popovers`): hoje só há as amostras fixas `COLORS` e `HIGHLIGHTS`. Pôr um campo `#rrggbb` com amostra (e/ou três deslizantes RGB) e aplicar com `chosen_color`/`chosen_highlight`. O mide-ui não tem seletor de cor; `parse_hex` existe só como função privada em `richtext/docx.rs`.
3. **Triângulos clássicos do TextEdit na régua:** o Mac mostra triângulos pretos deitados em cada parada padrão (a cada 0,5 in, aqui `TAB_STOP` = 36 pt em `richtext/layout.rs`) ao longo da régua. Hoje só desenhamos as personalizadas. Desenhar as padrão, em cinza escuro, depois do recuo da primeira linha e antes da margem direita; no Mac definir uma parada remove as padrão à esquerda dela (alinhar `tab_width` a isso). Imagens de referência: as que o usuário mandou (TextEdit com régua e triângulos).

Estado: nada foi commitado. O diff mistura as refatorações de `let` encadeado que o Claude deixou (docx, layout, mod, odt, pdf, render, spell, main) com as alterações desta sessão (imagem, face da fonte, tabulações, popovers, recorte).

## Configurações → Itens de início e som de mover para a Lixeira (2026-10-25)

- **Itens de início** (pedido do usuário): nova seção nas Configurações, como os "Itens de início de sessão" do Mac. Lista os apps e comandos que abrem ao entrar na sessão, no formato do freedesktop (`~/.config/autostart` e as pastas do sistema), cada um com interruptor. Os do sistema não são apagados: desligar grava no usuário um arquivo com o mesmo nome e `Hidden=true` (o compositor já dá preferência ao do usuário). "Adicionar app…" busca entre os apps instalados; "Adicionar comando…" pede nome e comando, com "Escolher…" abrindo o seletor de arquivos do mide para um script. Itens do usuário têm o botão de remover. Biblioteca em `src/platform/login_items.rs`, com teste; `mide-settings login-items` abre direto na seção.
- **Som de papel amassado** ao mover para a Lixeira (pedido do usuário): evento `trash-move` no tema de sons, tocado pela função comum `places::move_to_trash` (vale no Arquivos, área de trabalho, dock, captura, launcher). Esvaziar a Lixeira ganhou um amassado mais longo com a queda no fundo. O mesmo som pedido várias vezes em 300 ms toca uma vez só (mover 20 arquivos não dá 20 sons). Nos testes de unidade nenhum som toca.

## Mostrar a mesa e luzes das janelas que perdiam a cor (2026-10-25)

- **Mostrar a mesa** (pedido do usuário, como no macOS Sonoma/Tahoe): clicar num espaço vazio do papel de parede afasta todas as janelas para a borda mais próxima (fica uma faixa de 56 px à mostra), com animação de deslizar (380 ms; sem animações, na hora). Elas voltam com outro clique no papel de parede, Esc, um clique numa das faixas (o clique não chega ao app), ao focar uma janela pela dock ou Alt+Tab ou quando um app novo abre. Super+D faz o mesmo (antes minimizava tudo, o que deixava o VS Code travado ao voltar, A24). O `mide-desktop` avisa o compositor (`reveal` no canal de controle) quando o clique cai fora dos ícones; sem o `mide-desktop`, o compositor trata o clique sozinho. Interruptor em Configurações → Papel de parede ("Clicar no papel de parede mostra a mesa", `[desktop] click_reveal`, ligado por padrão). Ao voltar, a janela de cima recebe o foco de novo. Pendente: com dois monitores, a janela afastada para o lado da outra tela aparece nela.
- **Luzes cinzas com a janela em foco** (bug do usuário com o VS Code): (1) o compositor pintava as luzes, a sombra e o contorno pelo estado que o app já tinha confirmado; apps parados (Electron) demoram a confirmar e a janela parecia sem foco. Agora vale o estado decidido pelo compositor, e a troca de foco pede um quadro. (2) O configure inicial saía antes do primeiro commit do app (o protocolo não permite), e o aviso seguinte de "ativa" podia se perder: agora o configure inicial sai no primeiro commit, já com o estado ativo, e o teclado só é dado à janela nova depois dele (o foot caía com o teclado antes do configure). (3) O mide-ui pinta as luzes e a seleção pelo estado "ativa" do xdg-shell (`Input::window_active`), não só pelo teclado: um menu ou painel que pega o teclado não deixa a janela com cara de inativa.

## Mesa com várias telas, aviso que abre o arquivo e menus sem estourar (2026-10-25)

- **Mesa com dois monitores** (bug do usuário): a janela afastada ia parar na tela vizinha. Agora cada janela fica presa à tela onde tem o centro: desliza até a borda dela, e o pedaço que passa da borda não é desenhado na outra tela nem pega cliques lá, até terminar de voltar (`reveal_homes`). Teste novo na seção de monitores.
- **Clique no aviso "Gravação salva" / "Captura salva"** abre o arquivo (o vídeo no player padrão, a imagem no visualizador; várias telas abrem a pasta). O aviso leva o caminho numa dica do mide (`x-mide-open`), e o servidor de notificações abre com o app padrão, mesmo que o programa que avisou já tenha fechado.
- **Menus do mide-ui** cortam com "…" os itens que não cabem (antes o texto passava da borda); no Arquivos o item ficou só "Comprimir", como pedido.
- Seções 04 e 20 da bateria: coordenadas da barra do Terminal atualizadas para a janela de conteúdo inteiro.

## Som: escolher a saída e a entrada; papel amassado refeito (2026-10-25)

- **Saída e entrada de som** (pedido do usuário): o painel de som da barra mostra a lista "Saída" (cada aparelho num círculo, o escolhido em azul, como no Mac); clicar passa o som de todos os apps para ele (`wpctl set-default`). Configurações → Som ganhou a lista de saídas, e a seção Entrada (microfones, com o volume de entrada). A lista vem do `wpctl status` (`system::parse_audio_devices`, com teste), com o nome do aparelho sem o perfil quando não há dois do mesmo aparelho.
- **Papel amassado** (o usuário achou parecido com uma arma engatilhando): a síntese virou um chiado agudo que sobe e desce em rajadas, com uns cem estalinhos de 1 a 3 ms dentro delas, sem graves. Teste confere que a energia fica nos agudos (acima de 3 kHz). O tema de sons é refeito sozinho (versão 3).

## Cursor de texto na barra de título e ponteiro travando (2026-10-25)

- **Cursor de texto preso** (bug do usuário): o compositor mantinha o último cursor pedido por um app (o de texto do VS Code) quando o ponteiro ia para a barra de título desenhada pelo mide, para um lugar sem nada ou para um app que não pede cursor (os do mide-ui). Agora, ao trocar a superfície sob o ponteiro, volta a seta, e o app novo pede o dele em seguida. A barra de título do mide não passa mais o movimento para a área de trabalho que fica atrás.
- **Ponteiro travando às vezes**: o log da sessão mostrou o libinput reclamando ("event processing lagging behind by 26ms"): o laço do compositor ficou ocupado desenhando. Causa principal: com o cursor desenhado por um app (VS Code, navegadores, GTK), cada movimento do mouse redesenhava a tela inteira. Agora esse cursor também vai para o plano de cursor da placa (lido do buffer do app; volta ao desenhado se a escala não bate ou o buffer não é de memória), e mover o mouse não redesenha nada. Quadros acima de 12 ms ficam no log ("quadro demorado", no máximo um a cada 5 s) para achar outras causas. Só no backend DRM; `MIDE_SW_CURSOR=1` volta ao cursor desenhado.

## Cor de destaque, deslizantes, menu de idiomas e som da Lixeira macio (2026-10-25)

- **Cor de destaque** (pedido do usuário): Configurações → Aparência ganhou a fileira de cores do Mac (Azul, Roxo, Rosa, Vermelho, Laranja, Amarelo, Verde, Grafite), com tons próprios para o claro e o escuro que aguentam texto branco por cima. Vale na hora para os apps do mide-ui, a barra (menus, painéis, deslizantes) e o Terminal (`[appearance] accent`, `mide::kit::ACCENTS`, `system_accent`). Componente novo no kit: `ui.color_choice` (rótulo, nome da cor e bolinhas, a escolhida com ponto branco).
- **Deslizantes da central de controle** (Tela e Som) na cor de destaque, com botão branco na ponta (antes a parte cheia era branca).
- **Menus da barra dentro da tela**: a posição passou a usar a largura real do menu; o de idiomas, mais largo, cortava na borda direita.
- **Som da Lixeira** (o usuário achou o anterior um chiado ruim): um sopro curto e macio, sem estalos, baixinho; esvaziar termina com um baque leve. Teste confere que não há saltos bruscos e o volume é baixo.
- **Reorganização de `src/`**: compositor em `src/compositor/`, biblioteca por assunto (`platform`, `shell`, `applications`, `storage`, `documents`), caminhos curtos mantidos.

## Avisos clicáveis na central de notificações (2026-10-25)

- Os cartões da central (painel do relógio) são clicáveis, com destaque ao passar o ponteiro: o aviso de captura ou gravação salva abre o arquivo; os outros trazem para a frente o app que avisou (dica `desktop-entry`, por exemplo o navegador depois de um download), ou o abrem. O banner sem ação do app faz o mesmo (como no Mac). O histórico guarda o arquivo e o app (`notify::Entry::open`/`app_id`, linhas antigas continuam valendo); `notify::activate` faz a ação.

## Encaixe de janelas pelo topo e painel de layouts (2026-10-25)

- Pedido do usuário (como no Zorin, ChromeOS e Windows 11): arrastando uma janela até encostar na barra superior, o terço esquerdo da tela põe a janela na metade esquerda, o terço direito na metade direita e o meio na tela inteira. No meio abre também um painel de layouts no topo (metades, 2/3 + 1/3, terços, metade + quartos, quartos): passar sobre uma célula mostra onde a janela vai ficar e soltar a põe ali. Uma prévia translúcida na cor de destaque acompanha o arrasto; Esc cancela; vale na tela sob o ponteiro (várias telas). Tudo desenhado pelo compositor (`src/compositor/snap.rs`, com testes), e a seção 04 da bateria ganhou os três casos.
- A barra de nível do aviso de volume e brilho também segue a cor de destaque.

## Player de Vídeo nativo e vídeo tocando no ícone do Arquivos (2026-10-25)

- **Decisão do usuário (2026-10-25):** o `ffmpeg` (já dependência do mide) decodifica como programa à parte; o player é do mide (janela, controles, relógio, sincronia).
- **Núcleo** `mide::media::video` (pasta nova `src/media/`): `probe` (duração, tamanho, quadros por segundo e som pelo `ffprobe`), `Player` (um `ffmpeg` entrega quadros RGBA já no tamanho da tela por um cano, lidos numa thread com fila de 3; outro toca o som direto no PipeWire/PulseAudio; pausar e pular recomeçam os dois na posição nova; redimensionar recomeça no tamanho novo), com testes que tocam um vídeo de verdade.
- **`mide-player` ("Player de Vídeo")**, como o QuickTime do Tahoe: vídeo sobre preto na janela inteira, luzes e título no topo, cápsula escura com voltar/avançar 15 s, tocar/pausar, volume e a barra de tempo na cor de destaque (arrastável, o quadro acompanha), que somem 2,5 s depois do mouse parar. Teclado: Espaço, ←/→ (5 s), ↑/↓ (volume), M (mudo), Ctrl+O, Ctrl+W; menus Arquivo e Reprodução (Repetir, Sem som) na barra. Janela no tamanho do vídeo (até 960x540). `.desktop` com os tipos de vídeo e padrão dos vídeos na sessão do mide. Falta: tela cheia.
- **Arquivos**: nos vídeos, um botão redondo de tocar aparece sobre a miniatura (com o ponteiro em cima); clicar toca o vídeo no próprio ícone, com som, como no Finder; clicar de novo pausa; sair da pasta para.
- `ui::draw::copy_rgba`: cópia rápida de um quadro (linha a linha, sem misturar transparência).

## Framework de apps nativos: o mide-ui como pacote próprio e o `mide-new` (2026-10-25)

- **Pacote `mide-ui`** (`crates/mide-ui`, workspace com dois pacotes): o kit, o desenho de baixo nível e os 11 auxiliares que eles usam (configuração, canal do compositor, sons, menus na barra, durações das animações, apps instalados, ícones, apps padrão, arquivos, lugares, miniaturas) saíram do pacote `mide` para um pacote só deles, **sem o Smithay do compositor**: um app de fora depende só do `mide-ui` (`mide-ui = { git = "https://github.com/fabioaacarneiro/mide" }`). O `mide` usa o `mide-ui` e repassa os módulos (`mide::kit`, `mide::places`...), então nada mudou nos programas do mide. `cargo build`/`cargo test` na raiz valem para os dois (`default-members`); os exemplos do kit (`mide-ui-demo`, `kit-telas`) foram para o pacote do framework (`cargo build --workspace --bins --examples`). Documentação do pacote com um exemplo que compila, README próprio.
- **`mide-new "Nome do App"`** (`--dir`, `--local`): cria um projeto pronto (`Cargo.toml` com as dependências otimizadas em desenvolvimento, `src/main.rs` com uma janela do Tahoe — barra lateral de vidro com seções, barra de ferramentas, cartões, campo de texto, lista, interruptor e menus na barra superior —, o `.desktop` e um README com como instalar). Testado gerando, compilando e usando o app (as notas entram na lista).
- `docs/mide-ui.md` explica o pacote e o `mide-new`; os exemplos usam `mide_ui::kit`.
- Falta decidir a licença do projeto (o repositório não tem arquivo de licença; o pacote ficou sem o campo `license`).

## mide-ui fora do mide e projeto separado (2026-10-25)

- **Decisões do usuário (2026-10-25):** o framework vira o projeto `fabioaacarneiro/mide-ui`, para qualquer desktop Linux com Wayland, e o mide passa a depender dele; licença MIT ou Apache-2.0. O projeto está pronto em `~/Projetos/mide-ui` (licenças, guia, mapa do Tahoe, `docs/roadmap.md`), esperando o repositório ser criado no GitHub (o `gh` não está conectado); até lá, o mide usa a cópia em `crates/mide-ui`, que é a principal (as mudanças são copiadas para o projeto separado).
- **Fora do mide** (`control_client::on_mide`; `MIDE_UI_STANDALONE=1` força o modo para testar): barra de título própria no visual do Tahoe nas janelas comuns (luzes, menus do app dentro dela, título, arrastar e duplo clique), cantos arredondados pelo próprio app, tema claro/escuro e cor de destaque do sistema pelo portal do freedesktop (lidos numa thread: sem portal, a interface não trava), vidro desligado. Dentro do mide, nada muda. Exemplo novo `janela-comum` (janela comum com menus).
- **Menus do kit**: um menu aberto por clique rápido (apertar e soltar no mesmo quadro) fechava na hora, como se fosse um clique fora; agora o quadro em que ele abre não o fecha.

## Arquivos: desfazer, Ir para a pasta e menus do Finder; foco de janelas novas (2026-10-25)

- **Desfazer (Ctrl+Z)**, como o ⌘Z do Finder: Lixeira (os itens voltam ao lugar), renomear, mover (arrastar para uma pasta) e o que foi criado (colar, duplicar, nova pasta/arquivo, copiar arrastando: vai para a Lixeira). Até 50 operações; vários itens mandados à Lixeira de uma vez desfazem juntos.
- **Ir para a pasta (Ctrl+Shift+G)**: caminho com `~`, absoluto ou relativo à pasta aberta; um arquivo abre a pasta dele com ele escolhido; pasta que não existe avisa no próprio diálogo.
- **Menus do Finder na barra superior**: Arquivo (Nova pasta, Novo arquivo, Abrir, Obter informações, Renomear, Duplicar, Mover para a Lixeira), Editar (Desfazer com o nome da operação, Copiar, Colar, Selecionar tudo), Visualizar (Ícones, Lista, Colunas, pré-visualização, ocultos), Ir (Voltar, Avançar, Pasta de cima, Pasta pessoal, Área de trabalho, Documentos, Downloads, Lixeira, Ir para a pasta…) e Janela.
- **Bug (regressão de 2026-10-25):** janelas novas com a barra do mide ficavam sem foco: a resposta à decoração mandava um configure antes do primeiro commit do app, e o foco "depois do configure inicial" não acontecia. Agora o modo vai junto do configure inicial e o foco vem no primeiro commit de qualquer jeito. Achado pela bateria (seção 23).
- Testes: o filtro de log dos cenários aceita os nomes novos dos módulos (`mide_ui::storage::places`...); seção 07 com as coordenadas do Terminal novo.

## Encaixe parado e desencaixe, Finder (desfazer, Ir para a pasta, menus), Abrir com e instalador (2026-10-25)

- **Encaixe** (pedidos do usuário): sobre uma zona de encaixe (ou o painel de layouts) a janela fica parada, só a prévia mostra o destino, e ela assume o formato ao soltar; arrastar uma janela encaixada (maximizada, metade, terço, quarto) a desencaixa, de volta ao tamanho de antes, sob o ponteiro no mesmo ponto proporcional (`wm::unsnap_for_drag`). Teste novo na seção 04.
- **Arquivos = Finder (B26)**: desfazer (Ctrl+Z) de Lixeira, renomear, mover, colar, duplicar e criar (pilha de 50; vários itens mandados à Lixeira juntos viram uma operação); "Ir para a pasta…" (Ctrl+Shift+G, aceita `~` e arquivos); menus do Finder na barra superior (Arquivo, Editar com "Desfazer <operação>", Visualizar, Ir com Pasta pessoal/Área de trabalho/Documentos/Downloads/Lixeira, Janela).
- **Abrir com** (o usuário achou a janela feia): como a do Mac, com o ícone e o nome do arquivo, busca, apps recomendados numa grade de ícones (o padrão marcado), "Mostrar todos os apps"/outros apps na busca, "Sempre abrir arquivos deste tipo com este app" e Cancelar/Abrir (duplo clique abre); cabe em janelas baixas.
- **Instalador de AppImage** (pedido do usuário, com a foto de uma imagem de instalação do Mac): sem botões enquanto espera; título grande no meio, "Arraste o app para a pasta Aplicativos", ícones maiores e seta grossa na cor de destaque; botões só no fim (Abrir). Testes da seção 32 passaram a arrastar.
- **Ícones**: AppImage com o ícone de AppImage do tema (o gerador de miniaturas do sistema devolvia uma folha preta genérica); .deb e .rpm com os ícones deles.
- **Vídeo no ícone**: o quadro é sempre encaixado no tamanho atual do ícone (o usuário viu um quadro maior que o ícone; não reproduzido aqui).

## mide-ui publicado e o mide usando o projeto (2026-10-25)

- O framework foi publicado em **github.com/fabioaacarneiro/mide-ui** (licença MIT ou Apache-2.0, guia, mapa do Tahoe, plano para rodar em qualquer desktop, exemplos `mide-ui-demo` e `janela-comum`). O mide deixou de ter a cópia interna (`crates/mide-ui` saiu) e depende do projeto pelo git; o `Cargo.lock` fixa o commit. O exemplo `kit-telas`, usado pela bateria, voltou para `examples/` do mide. O `mide-new` gera apps apontando para o repositório novo (`--local` usa o clone ao lado, `../mide-ui`). Como mexer nos dois juntos está no `ANNOTATIONS_OF_AGENT.md`.

## Painel de prévia do Arquivos: maior e com o vídeo tocando (2026-10-25)

- Pedido do usuário: a linha divisória do painel de prévia se arrasta (de 220 pontos até 60% da janela, destacada na cor de destaque com o ponteiro em cima) e a prévia cresce com o painel; nos vídeos, um botão de tocar no meio da prévia toca o vídeo ali, com som (pausar com o ponteiro em cima), parando ao escolher outro item.

## Instalador sem botões no fim e ícone dos AppImages (2026-10-25)

- Instalador de AppImage (o usuário achou os botões do fim sem sentido e cortados): nenhum botão em nenhuma etapa; no fim, uma linha centralizada diz que o app foi instalado (a janela fecha pela luz vermelha ou Esc; Enter abre o app instalado).
- Ícone dos AppImages no Arquivos (o usuário viu o ícone do app instalado virar o genérico): a miniatura do sistema voltou (o ícone do próprio app); só a folha genérica em preto e branco que o gerador devolve para AppImages sem ícone é trocada pelo ícone de AppImage do tema (no mide-ui).

## Área de trabalho: arrastar ícones e diálogo na frente das janelas (2026-10-25)

- Pedido do usuário: o arquivo criado na área de trabalho não se arrastava, e o diálogo Renomear abria atrás das janelas, sem dar para ver o que se digitava.
- Arrastar ícones: o ícone segue o ponteiro e cai na célula mais perto da grade (como o "Alinhar à grade" do Mac); se já havia outro ícone lá, os dois trocam de lugar. Os lugares ficam em `~/.local/state/mide/desktop-positions` (uma linha por item: coluna a partir da direita, linha, nome); renomear mantém o lugar; itens novos ocupam os primeiros lugares livres. Soltar em cima de uma pasta move o item para dentro dela (a pasta fica destacada durante o arrasto).
- Diálogos (renomear, criar, confirmar um programa): a camada da área de trabalho sobe para a frente das janelas e pega o teclado enquanto o diálogo aparece, e volta para trás quando ele fecha. Novo no mide-ui: `Ui::set_raised` (troca a camada de Bottom para Overlay pelo `set_layer` do layer-shell).
- Testes: 3 cenários novos na seção 13 (arrastar muda o lugar, soltar na pasta move, renomear com o Editor de Texto na frente); seção 13: 8/8.

## Área de trabalho: renomear com Enter, como no Finder (2026-10-25)

- Pedido do usuário: renomear com Enter como no Mac. Enter (e "Renomear…" no menu, e Ctrl+R) troca o nome embaixo do ícone por um campo de texto, com o nome sem a extensão já escolhido; Enter confirma, Esc cancela, clicar fora confirma. O campo é mais largo que o ícone e não passa da borda da tela. Abrir pelo teclado passou para Ctrl+O e Ctrl+↓ (⌘O/⌘↓), como no Finder.
- "Nova pasta" e "Novo arquivo" criam na hora com um nome livre e já abrem o campo do nome (o diálogo de criar e renomear saiu). Enquanto o campo está aberto, a camada sobe para a frente das janelas (`Ui::set_raised`), para o nome digitado nunca ficar escondido.
- Testes: seção 13 com 9/9 (Ctrl+O abre; Enter renomeia no lugar com o Editor de Texto na frente).

## Arrastar para os apps, nomes longos e som da Lixeira (2026-10-25)

- **Arrastar da área de trabalho para um app** (pedido do usuário: o ícone passava por trás do Editor de Texto): o arrasto da área de trabalho passou a ser o arrasto do Wayland (`ui.start_drag`), com o ícone desenhado pelo compositor por cima das janelas. Soltar na própria área de trabalho muda o lugar do ícone (ou entra na pasta sob o ponteiro); soltar numa janela entrega o arquivo a ela. Arquivos de outros apps soltos na área de trabalho são copiados para ela (ou para a pasta sob o ponteiro).
- **Apps do mide abrem o que é solto neles** (regra para os apps que abrem coisas): o Editor de Texto abre o arquivo (nesta janela se está vazia, senão numa nova; imagem num documento formatado entra no texto, como no TextEdit), o Player toca o vídeo e o Editor de Capturas abre a imagem.
- **Nomes longos** (no mide-ui, vale para todos os apps): nos ícones, o nome ocupa até duas linhas e é cortado no meio guardando a extensão ("prestaç…do.pdf"); escolhido, aparece inteiro, por cima dos vizinhos (na camada de cima); com o ponteiro em cima, uma dica mostra o nome completo. Nas listas (`tree_row`, `list_row`), nome cortado mostra a dica. O cabeçalho da lista do Arquivos tem as divisórias arrastáveis (`list_header_resizable`): a coluna Nome cresce quando as outras encolhem; as larguras ficam guardadas em `files-view.toml` (`list_widths`).
- **Som da Lixeira** (pedido do usuário): esvaziar a Lixeira e apagar um item para sempre tocam o mesmo som de mandar para a Lixeira (também no tema de sons `trash-empty`, versão 5).
- Testes: seção 13 com 10/10 (novo: arrastar o ícone para o Editor de Texto abre o arquivo); seções 02, 25 e 33 sem falhas; 26 com a falha antiga do ShowItemProperties (não tocada). Capturas conferidas: nomes em duas linhas, nome inteiro escolhido, dica e coluna Nome alargada.

## Arquivos e área de trabalho como o Finder, menus de vidro, Writer e o novo Code (2026-10-26)

Pedidos do usuário (com fotos do Finder e da mesa do Mac): seleção de vários itens com o visual do Mac, menus com todas as opções e translúcidos, retângulo de seleção na área de trabalho, arquivos criados onde se clicou, discos no canto, Novo arquivo com tipos que abrem de verdade, ponteiro de "importar" ao arrastar, pastas que abrem ao segurar o arrasto, o editor que caía na interface simples, imagens que não entravam no editor e um editor de código como o TextMate.

**mide-ui (para todos os apps)**
- Menus de contexto de vidro: o conteúdo da janela atrás deles é desfocado (três passadas de média) e clareado; numa camada transparente (área de trabalho), o compositor desfoca o que está atrás. Largura automática até o texto mais longo caber.
- Submenus (`m.submenu(ícone, "Abrir com", |m| ...)`), abertos com o ponteiro em cima, com a setinha.
- Seleção em bloco nas listas (`ui.join_selection`): itens seguidos escolhidos viram um bloco com os cantos só nas pontas; o azul da seleção é o tom forte do Finder (`selection_tone`).
- Ladrilho escolhido sobre o papel de parede como na mesa do Mac (quadrado escuro translúcido com borda clara; uma cápsula azul por linha do nome).
- `Window::accepts_files()`: só as janelas que recebem arquivos aceitam o arrasto (o compositor mostra "copiar" só nelas).
- Área de texto: `current_line`, `indent`; `ui.set_mono_font`, `ui.mono_fonts`, `ui.take_key`.

**Compositor**
- Ponteiro do arrasto pelo evento do protocolo: quando o app sob o ponteiro escolhe "copiar" (`wl_data_offer.set_actions`, recebido pelo `action_choice`), o ponteiro vira o de copiar (seta com "+"); trocando de janela, volta à seta até a nova dizer que aceita.

**Arquivos**
- Menu de contexto do Finder para um ou vários itens: Nova pasta com a seleção, Abrir, Abrir com › (apps, com o padrão primeiro, e "Outro…"), Abrir em nova janela, Abrir no Terminal, Mover para a Lixeira, Obter informações, Renomear, Comprimir/Extrair, Duplicar, Criar atalho, Visualização Rápida, Copiar, Copiar como caminho, Etiquetas, Ações rápidas › (girar imagens e converter PNG/JPEG), Nova pasta e Novo arquivo › aqui dentro, Mover para › e Copiar para › (as pastas do usuário).
- Novo arquivo › por tipo, no vazio e nas pastas, criando documentos válidos (`mide::templates`).
- Seleção em bloco na lista; pastas de mola (segurando um arrasto, daqui ou de outro app, em cima de uma pasta por ~1 s, a janela entra nela); Copiar também vai para a área de transferência do sistema (endereços `file://`).

**Área de trabalho** (reescrita)
- Vários escolhidos (clique, Ctrl+clique, Ctrl+A) e o retângulo de seleção do Mac (véu claro, borda branca).
- O que o menu do botão direito cria (Nova pasta, Novo arquivo › tipos, Colar) aparece no lugar do clique; o que chega pelo teclado (Ctrl+V) ou de outros programas vai para o próximo lugar livre a partir do canto de cima à direita.
- Discos (pendrives, HDs externos, CDs/DVDs montados em `/media`, `/run/media` e `/mnt`) aparecem primeiro, no canto de cima à direita, com Abrir e Ejetar (`udisksctl`, ou `gio mount -u`).
- Miniaturas de fotos, PDFs e vídeos com a borda branca; menu do Finder (como no Arquivos); Copiar/Colar; Organizar; arrastar vários (mantendo a distância entre eles); pasta de mola (segurar o arrasto numa pasta abre a pasta no Arquivos, e o arrasto continua lá).

**Writer** (`mide-writer`, antes `mide-text`)
- Renomeado (pedido do usuário: ferramenta de quem escreve). A interface é sempre a de documento: texto simples entra como documento; arquivo vazio (o "novo arquivo" de antes, com zero bytes, que causava o erro) abre como documento novo; arquivo que não dá para ler mostra o aviso e abre um documento novo sem nome, para não gravar por cima do original.
- Imagens: PNG e JPEG já entravam (conferido com o botão da barra e uma foto `.JPG`); agora WebP, GIF e BMP também (viram PNG, o que o DOCX/ODT/RTF guardam), pelo botão, pelo menu e soltando na janela.

**Code** (`mide-code`, novo, inspirado no TextMate)
- Núcleo `mide::code`: `lang` (mais de 25 linguagens, pelo nome, extensão ou primeira linha), `highlight` (leitor próprio por família: C e parecidas, `#`, SQL, Lua, dados, marcação, Markdown), `lsp` (cliente próprio: JSON-RPC com `Content-Length`, `initialize` pedindo UTF-8, abrir/mudar/salvar/fechar, diagnósticos, completar, definição, hover; posições convertidas de UTF-16), `config` (`~/.config/mide/code.toml`), `project` (lista do projeto sem pastas geradas e busca aproximada).
- App: gaveta com a árvore do projeto, abas, Ir para arquivo/linha, buscar e substituir, comentar, duplicar, linguagem no menu Visualizar, Preferências (fonte, tamanho, números de linha, linha atual, recuo, gaveta, servidores de linguagem com adicionar/editar/remover e o estado de cada um), erros sublinhados com a mensagem no fim da linha e a contagem no rodapé, completar perto do cursor, ir para a definição, dica do símbolo. Padrão para texto e código na sessão (`mide-mimeapps.list`); o Writer fica com RTF/DOCX/ODT.
- Testes: 12 testes do núcleo (inclusive um servidor LSP de mentira em Python que manda um diagnóstico); no app, conferido por captura com o servidor de mentira (sublinhado, mensagem "ruim" e "1 erro(s)"). O rust-analyzer desta máquina é só o atalho do rustup (não instalado), e o Code mostra "não disponível".

**Testes**: seções 13 (11/11, com a pasta de mola), 15 (7/7, agora no Code), 25, 26 (a falha antiga do ShowItemProperties), 33; capturas conferidas: retângulo de seleção, pendrive, submenu de vidro, lista em bloco, menu do Finder, Writer com aviso, Code com cores e diagnóstico.

**Documentação**: README com a seção "Instalação manual (para testar)" (pedido do usuário); E13 (enviar arquivos por Bluetooth e Wi-Fi) registrado para depois.
- Bateria completa (2026-10-26): 480 ok, 68 falhas, todas em seções que já falhavam antes (calculadora, seletor do portal, janela com a gnome-calculator, barra, configurações, atalhos, buscador, terminal, captura, senha); a seção 22 e a 31 passaram a fechar inteiras. As falhas novas eram da seção 14 (posições do menu antigo do Arquivos) e foram corrigidas: 30/31 (a que sobra, "barra superior sobre vidro", falha igual com os programas de antes das mudanças). A seção 04 travou de novo num `mide-portal` de teste que segurava a saída do cenário (encerrado à mão). Submenus passaram a tolerar a passagem por outras linhas (300 ms) indo até eles.

## Code: ajustes do E11 que não dependem do mide-ui (2026-10-26)

**O que mudou no Code (`mide-code`)**
- **Barra de ferramentas (1):** o botão de abrir arquivo tem o ícone de documento (`text-x-generic-symbolic`) e o de abrir pasta o de pasta; cada botão só de ícone tem a dica do mide-ui (`ui.tooltip`, com o atalho): gaveta, abrir arquivo, abrir pasta, salvar, buscar, terminal e Preferências. O grupo de botões não tem uma resposta por botão, então o Code monta a resposta de cada pedaço (40 pontos) a partir do `ui.last_rect()`.
- **Gaveta do projeto (5):** divisória arrastável entre a gaveta e o editor (largura guardada em `drawer_width` no `code.toml`, entre 150 e 600); arquivos abertos em abas com fundo cinza leve e o da aba atual com a seleção (na cor de destaque com a janela em foco); nome do projeto no topo com margem; menu de clique direito num item (Novo arquivo…, Nova pasta…, Renomear…, Duplicar, Mover para a Lixeira, Copiar caminho, Mostrar no Arquivos, Abrir no Terminal) e no fundo da gaveta (os de criar e os da pasta do projeto), reaproveitando `mide::files` (criar com nome, renomear, duplicar), `mide::places` (Lixeira, copiar o texto, abrir o terminal) e o `mide-files --select` do Mostrar no Arquivos. Renomear já escolhe o nome sem a extensão; abas e pastas abertas acompanham o nome novo; abas sem alterações de um arquivo que foi para a Lixeira fecham. "Abrir no Terminal" abre no terminal integrado (o Terminal do mide é a reserva).
- **Divisão do editor (6):** dois painéis, lado a lado ou um em cima do outro (Visualizar → Dividir à direita/embaixo, Ctrl+\ e Ctrl+Shift+\, Juntar os painéis), com a divisória entre eles arrastável e a linha de destaque no painel em foco; arrastar uma aba ou um arquivo da gaveta até a borda do editor (um quarto do tamanho perto da borda) divide para aquele lado, com a prévia da metade em azul enquanto arrasta; solto no meio, abre no painel em foco. Clique num painel dá o foco a ele (a aba dele vira a atual).
- **Terminal integrado (7):** painel embaixo do editor (Ctrl+J, Ctrl+`, botão da barra, Visualizar → Terminal) com o emulador do mide (`mide::terminal`: PTY, grade, cores do tema Claro/Escuro do Terminal conforme a aparência), o shell na pasta do projeto, divisória arrastável (altura em `terminal_height`), rolagem do histórico pela roda, Ctrl+Shift+V cola. Com o painel em foco, as teclas vão ao programa (Ctrl+C, Ctrl+W...) e só Ctrl+J/Ctrl+` fecham o painel.
- **Servidores de linguagem num arquivo (8):** `~/.config/mide/code-servers.toml` (um `[[server]]` por servidor, com a explicação no topo); Preferências → "Editar servidores de linguagem…" (e Editar → Servidores de linguagem…) cria o arquivo com os servidores atuais e abre no Code; ao salvar, o Code lê de novo e reinicia os servidores; com erro, mantém os de antes e mostra a linha errada na barra de status. Sem o arquivo valem os do `code.toml` antigo (lidos, não mais gravados) ou os padrões. As Preferências ficaram mais compactas (cabem na janela) e mostram só o resumo dos servidores.
- **Completar do LSP (9):** Tab vai ao próximo, Shift+Tab ao anterior (o Shift+Tab chega como ISO_Left_Tab), ↑/↓ também, Enter aceita, Esc fecha; clique num item também aceita; a lista mostra 10 itens e acompanha o escolhido. Novo atalho Alt+Espaço (o Ctrl+Espaço é o buscador do mide e não chega aos apps na sessão); o espaço que o Alt+Espaço digitaria é tirado.
- **O básico (10):** buscar e substituir no arquivo (anterior/próximo, Substituir, Todos, diferenciar maiúsculas, contagem), buscar e substituir no projeto (Ctrl+Shift+F: lista das linhas, clique abre o arquivo na linha; substituir grava os arquivos fechados e troca no texto das abas abertas), ir para a linha aceitando "linha:coluna", comentar linhas (alinhado no menor recuo), duplicar linha, mover linhas (Alt+↑/↓), ir para a definição também com Ctrl+clique (o F12 é do terminal de atalho do mide), próximo/anterior problema do LSP (F8/Shift+F8, com a mensagem no rodapé), salvar tudo (Ctrl+Alt+S) e reabrir o projeto, as abas, a aba atual e as pastas abertas da última vez (aberto sem argumentos; `~/.local/state/mide/code-session.toml`).

**Núcleo novo (`mide::code`, testável sem janela)**
- `edit`: bloco de linhas da seleção, comentar/descomentar, duplicar e mover linhas, buscar próxima/anterior (com e sem diferença de maiúsculas), contar, substituir todas, "linha:coluna".
- `search`: busca e substituição no projeto (só texto UTF-8 até 4 MB, sem pastas geradas, pulando os arquivos abertos).
- `panes`: borda onde soltar, prévia da metade, retângulos dos dois painéis, passo da lista de completar e a janela de itens à vista.
- `session`: o estado guardado (sem arquivos e pastas que sumiram).
- `config`: `drawer_width`, `terminal_height`, `code-servers.toml` (`parse_servers` com o erro e a linha em português, `servers_text`, `ensure_servers_file`).

**Ficou para depois (depende do mide-ui ou de mais trabalho)**
- Cursor de redimensionar sobre as divisórias (o mide-ui não expõe a forma do ponteiro); barra lateral em vidro líquido (4), Preferências como janela filha (3) e ícones sempre do tema do mide (2); múltiplos cursores.
- Terminal integrado simples: um shell só, sem seleção com o mouse, abas, imagens nem quadros desenhados (os caracteres de quadro vêm da fonte).
- Divisão em no máximo dois painéis; o mesmo arquivo nos dois painéis divide o mesmo estado (cursor e rolagem).
## Janelas de abertura e diálogos no centro (A26, 2026-10-26)

Pedido do usuário: os splashs de apps X11 não abriam no meio da tela.

**Compositor** (`wm.rs`, `State::center_dialog_once`, no primeiro quadro com conteúdo de cada janela)
- Diálogo com janela-pai (`xdg_toplevel.set_parent`; nos apps X11, o `WM_TRANSIENT_FOR` que o `xwayland-satellite` repassa como pai): abre centrado sobre a pai, sem sair da área útil da tela dela.
- Janela de abertura (splash) sem pai: abre no meio da área útil da tela onde está o ponteiro. Como é reconhecida: tamanho fixo (mínimo == máximo; o satellite manda assim as janelas `_NET_WM_WINDOW_TYPE_SPLASH`) ou pedido de "sem decoração" no `xdg-decoration` (modo `client_side`, que o satellite usa para as dicas do Motif) com menos de 2/3 da tela nas duas medidas. O pedido fica guardado na marca `WantsNoDecoration` (`state.rs`); o mide continua desenhando a barra dele.
- A cascata das janelas comuns não mudou; o seletor de arquivos e o pedido de senha continuam no meio como antes. O "Sobre este computador" (tamanho fixo) passou a abrir no meio.
- Funções puras `centered_in`, `centered_over` e `is_small`, com testes de unidade.

**Testes**: exemplo `examples/mide-janela-teste.rs` (sctk: janela fixa, sem decoração, pai com diálogo e comum) e a seção `tests/ui/36-centro.sh` (6 verificações, também com duas telas e o ponteiro na segunda). Seção `01-barra` com as verificações do "Sobre" atualizadas (posição nova, tamanho 330x610, minimizar pelo Super+H).

**Falta**: o usuário conferir com apps X11 de verdade (IDEs da JetBrains, GIMP, LibreOffice) e Wayland na sessão.

## Code com o mide-ui novo e vidro nas janelas filhas (E11, 2026-10-26)

Continuação do E11, usando o que o mide-ui ganhou (janelas filhas, vidro em janelas, divisórias com cursor, botões com dica e símbolos embutidos).

**Code** (`src/bin/mide-code/main.rs`)
- Barra de ferramentas com `tool_toggle` (gaveta) e dois `tool_group`: Abrir arquivo (ícone de documento), Abrir pasta (pasta) e Salvar; Buscar, Terminal e Preferências. Todos com a dica e os atalhos; os ícones são os símbolos embutidos do kit (iguais em qualquer tema). Saíram as dicas montadas à mão (`tips`, `piece`).
- Preferências numa janela filha própria (`ui.open_window("prefs", Window::new("Preferências do Code").glass())`, conteúdo em `App::window_view`): abre pelo botão, por Ctrl+, e pelo menu Code → Preferências… (de novo, fecha); as mudanças valem na hora e o `code.toml` é gravado ao fechar (`App::window_closed`); Esc e "Pronto" fecham; "Editar servidores de linguagem…" abre o arquivo numa aba da principal e fecha as Preferências.
- Gaveta do projeto na barra lateral de vidro do kit (`ui.sidebar_panel`): flutuante, com os botões da janela no topo, como a do Arquivos, e a divisória do kit (largura guardada ao soltar). A barra de ferramentas fica à direita dela; sem gaveta, com os botões da janela.
- Terminal embaixo do editor com `ui.split_vertical` e a divisão do editor com `ui.split` (lado a lado) e `ui.split_vertical` (em cima/embaixo): o ponteiro vira o de redimensionar sobre as divisórias, que são do kit. Saíram as divisórias feitas à mão (`Grip`, `grips`, `Layout`, `GRIP`). Os painéis continuam desenhados nas coordenadas da janela: as divisórias do kit só medem os retângulos (dentro de um `ui.clip`).

**Compositor**
- Vidro por janela filha (`render.rs`, `glass_key`): as regiões de vidro da janela sem pai vêm de `app:<app_id>`, e as de uma janela filha (com `set_parent`) de `app:<app_id>><título>` (espaço como `%20`, `%` como `%25`), o nome que o mide-ui manda. Antes, a filha (mesmo `app_id`) usaria o vidro da principal.
- Comando `features` no canal de controle, que responde `child_glass` (o mide-ui pergunta uma vez antes de pedir vidro numa filha).
- `wp_cursor_shape_v1` (Smithay `CursorShapeManagerState`): os apps pedem a forma do ponteiro pelo nome (redimensionar nas divisórias do mide-ui) e o mide desenha com o tema dele.
- A janela filha abre centrada sobre a principal pelo `center_dialog_once` que já existia (A26): conferido.

## Arquivos: barra lateral redimensionável (2026-10-26)

Pedido do usuário: a barra lateral do Arquivos (Favoritos e Lugares) muda de largura arrastando a borda dela.

- A borda da barra lateral se arrasta (faixa de 9 pt na borda direita do painel de vidro); o ponteiro vira o de redimensionar ao passar nela e durante o arrasto (`ui.set_cursor(Cursor::ResizeHorizontal)`). Largura entre 150 e 360 pt, sempre deixando 340 pt para o conteúdo (numa janela estreita, a barra encolhe só na tela; a largura escolhida volta quando a janela cresce).
- A largura fica guardada ao soltar, em `~/.local/state/mide/files-view.toml` (`sidebar_width`, junto da visualização das pastas e das larguras das colunas; `ViewMemory::sidebar_width` e `record_sidebar_width`, relendo o disco antes de gravar), e vale para todas as janelas do Arquivos.
- Nomes que não cabem terminam com "…".
- O visual continua o do Tahoe: painel de vidro solto da borda, botões da janela no topo, títulos de grupo, ícone na cor de destaque, escolhido numa pílula cinza, o vazio arrastando a janela e a lista rolando quando não cabe. Como a `sidebar_area` do mide-ui tem largura fixa (220) e o `sidebar_panel` não deixa os itens pegarem o ponteiro antes do arrasto da janela, a barra é desenhada pelo Arquivos com o que o kit oferece (`glass_fill`, `window_controls`, `scroll_area_showing`, `background`, `fixed_label`, `heading`, `window_drag_area`), e o conteúdo fica nas coordenadas da janela (`ui.at`), como antes.

## Testes desatualizados e o CRLF do Writer (2026-10-26)

- **Writer:** salvar um `.txt` que usava CRLF (fim de linha do Windows) gravava com LF desde que o Writer passou a abrir tudo como documento; agora mantém o CRLF. O teste de unidade passou a editar pelo documento formatado.
- **Barra superior sobre vidro:** o teste liga o fundo da barra (`[bar] background = true`), já que no visual do Tahoe a barra vem sem faixa de fundo.
- **"Obter informações" pelo portal:** o `mide-files --info` registra no log a mesma linha do menu do Arquivos.

## Editor de Capturas: zoom e o quadrado do Esboço (2026-10-26)

- Pedido do usuário: zoom na imagem do editor e o quadrado desenhado que virava círculo.
- **Quadrado virando oval**: o reconhecimento do Esboço (`mide::annotate::recognize`) separava retângulo de oval só pela fração da caixa que o traço cobre (retângulo a partir de 0,86); um quadrado feito à mão (cantos arredondados, bordas tremidas) fica perto de 0,8 e caía na oval. Agora, para formas fechadas que cobrem a caixa, ganha a que fica mais perto do traço: a distância média dos pontos às bordas da caixa contra a distância à elipse inscrita (`box_and_ellipse_error`). Teste de unidade com um quadrado tremido de cantos arredondados (retângulo) e uma oval tremida (oval).
- **Zoom**: Ctrl+roda (em volta do ponteiro), Ctrl+= e Ctrl+−, Ctrl+0 (ajustar à janela), Ctrl+1 (tamanho real) e o menu Visualizar (Ampliar, Reduzir, Tamanho real, Ajustar à janela), de 1x até 16x; ampliada, a roda desloca a imagem (Shift+roda para os lados). Por dentro, a "parte mostrada" passa a ser só o pedaço visível da imagem (`zoomed`), então o cache da imagem, as formas, o recorte e o desenho continuam iguais. Zoom volta a 1 ao abrir outra imagem.
- Testes: seção 28 com "quadrado à mão no Esboço vira retângulo" e "Ctrl+= amplia a imagem" (zoom 156%); as falhas "recortar e salvar" e "lápis" da seção já vinham de antes (a imagem passou a abrir em (300, 191), e os testes esperam (270, 171)).

## Menu Janela do Mac, retângulo de seleção único, Fechar pasta, zoom do Editor de Capturas e cursor agitado suave (2026-10-26)

Pedidos do usuário (com a foto do menu Janela do Mac mandada pelo Douglas).

- **Menu Janela como o do Mac, em todos os apps** (o da barra para apps sem menus, o `window_menu` do mide-ui e o "Janela"/"Window" publicado pelos apps): Minimizar, Preencher (ocupa a área útil), Centralizar, "Mover e redimensionar" (metades esquerda/direita/de cima/de baixo, os quatro cantos e Voltar ao tamanho anterior), "Lado a lado na tela" (esquerda/direita), Minimizar todas, Trazer todas para a frente (as janelas do app), "Mover para <outra tela>" (com mais de um monitor; a tela do notebook aparece como "Tela integrada", as outras pelo modelo) e a lista das janelas do app com ✓ na atual (clique traz a janela). Na barra, os submenus aparecem com recuo (como os dos apps). Compositor: verbos novos em `window <verbo>` (`fill`, `center`, `restore`, `left`, `right`, `top`, `bottom`, cantos, `minimize-all`, `front`, `output=NOME`) e a consulta `window-outputs` (o `outputs` já era das Configurações). Seção 37 da bateria.
- **Retângulo de seleção único** (`mide::kit::SelectionBand` no mide-ui, com `band_touches`): o mesmo desenho e comportamento na área de trabalho e no Arquivos. Cor tirada de `tile_text`: sobre o papel de parede, véu claro com borda branca (como na mesa do Mac); numa janela clara, cinza translúcido com borda cinza. Não começa no cabeçalho da lista nem no arrasto das divisórias de colunas (`Ui::header_dragging`), que antes começava o retângulo.
- **Code: Fechar pasta** (menu Arquivo e botão direito no fundo da gaveta): a gaveta some, os servidores de linguagem param e as abas dos arquivos da pasta fecham (as com alterações ficam); na próxima abertura o Code não volta à pasta.
- **"Sombra" do vidro atrás dos menus** (vista no menu da gaveta do Code): os menus de uma janela pediam também o vidro do compositor, que aparecia atrás da janela pelas partes translúcidas (a barra lateral). Agora só as camadas (área de trabalho) pedem esse vidro; nas janelas basta o borrão do próprio conteúdo.
- **Editor de Capturas: controle de zoom** na barra de baixo (como o do Arquivos): o tamanho em % no meio e o deslizante à direita, em escala logarítmica de 1x a 16x. Testes da seção 28 de recortar e do lápis com as coordenadas novas da imagem.
- **Cursor que cresce ao agitar o mouse, fluido:** antes, a imagem do tema trocava a cada 8 pixels (cada tamanho do Xcursor é um desenho diferente, lido do disco no meio da animação) e o ponto quente era arredondado. Agora o cursor grande vem de uma imagem só de alta resolução (o maior tamanho do tema: 96 px no Adwaita, 4x), lida uma vez (a seta já na abertura), e da metade dela feita dos mesmos pixels (para até 2x, com menos serrilhado); a placa só escala uma das duas a cada quadro, sem trocar de desenho. As curvas de crescer (300 ms) e voltar (420 ms) começam e terminam devagar; voltar a agitar enquanto encolhe retoma do tamanho atual. Teste de unidade confere que a escala nunca pula entre quadros.
- **Seletor de arquivos (Abrir/Salvar) no meio e compacto** (pedido do usuário, no Player): o painel fica no meio da janela (a altura vem do quadro anterior), com no máximo 700 pt de largura e a lista mais baixa; os avisos continuam no terço de cima, como no Mac (`Ui::modal_centered` para o seletor, `Ui::modal` para os avisos). Os ícones de contorno das listas (os lugares da barra lateral) saem na cor de destaque, brancos na linha escolhida; antes saíam pretos no tema escuro. Vale para todos os apps (componente do mide-ui).

## Atualizar só o que mudou (2026-10-27)

Pedido do usuário: o `data/mide-update` atrapalhava quem usa o mide enquanto atualiza (sempre reiniciava o shell, e o `--all` fecha as janelas). Agora ele compara a soma de cada programa de `target/release` antes e depois de compilar e reinicia **só os programas do DE que mudaram** (`mide-ctl restart shell <programas>`, novo no compositor: `restart_shell_only`), sem fechar janelas. Se o compositor mudou, só avisa (vale ao entrar de novo, ou com `--all`); apps que mudaram valem ao abrir de novo; nada mudou, nada é reiniciado. Um compositor antigo, que ainda não conhece os nomes, reinicia o shell inteiro (como antes).

## Ponteiro agitado fluido (2026-10-27)

Queixa do usuário na sessão de verdade: o cursor agitado "não aumenta e diminui com fluidez", "encolhe cortado, como se estivesse carregando" e "parece que troca imagens de tamanhos diferentes".

- **Causa medida:** o cursor crescido era desenhado com o `MemoryRenderBufferRenderElement` do Smithay passando só o tamanho de destino; sem o `src`, o Smithay usa esse tamanho como *recorte* da imagem. O cursor não escalava: mostrava o canto de cima da imagem de 48 ou 96 px, cortado, e a troca da metade para a inteira parecia outra imagem. Os quadros salvos no backend sem tela (`MIDE_DUMP_COUNT`) mostravam a seta recortada no crescer e no voltar; depois da correção, a seta inteira em todos os tamanhos.
- **Não era custo:** com o cursor desenhado na cena, agitando sobre a barra, a dock e a mesa, o quadro na GPU fica em ~0,6–0,8 ms (mediana; máximo 2 ms) e o vidro não é refeito pelo cursor (1 desfoque no cenário inteiro, o da partida): o cursor fica na frente de tudo e não entra na fonte do desfoque. Os "quadros demorados" do log da sessão coincidem com janelas abrindo e o launcher, não com o agitar.
- **Correção:** `src` com a imagem inteira; tamanho e ponto quente calculados sempre pela imagem grande (a metade só muda a amostragem, não a geometria, e o ponto quente deixou de ser arredondado).
- **Curva nova (`shake.rs`):** o cursor cresce acompanhando o chacoalhar, como no Mac: começa no 3º vaivém e o alvo sobe a cada vaivém até 4x no 7º; o tamanho segue o alvo por uma mola criticamente amortecida em forma fechada (só depende do tempo real, então quadros irregulares ou lidos várias vezes dão a mesma curva contínua), segura 300 ms depois do último vaivém e volta suave (mola mais mole). Chacoalhar no meio do voltar continua de onde está. O backend pede quadros enquanto a mola anda (`Shake::animating`), também no primeiro instante, quando a escala ainda é quase 1 (antes podia parar até o próximo movimento do mouse).
- **Para medir:** `MIDE_SCENE_CURSOR=1` faz o backend sem tela desenhar o cursor, o log de depuração traz a escala, a imagem e o tamanho por quadro (`cursor agitado: escala ...`), e `MIDE_DUMP_COUNT=N` salva N quadros seguidos a partir de `MIDE_DUMP_AT`.
## Arrastar o atalho do Eclipse na área de trabalho (2026-10-27)

Bug do usuário na sessão de verdade: arrastar o ícone do Eclipse na área de trabalho não mostrava nada seguindo o ponteiro, e o ícone dele também não aparecia. Causa: o atalho do Eclipse aponta para um ícone em XPM (`Icon=/opt/eclipse/.../icon.xpm`), formato que a biblioteca de imagens não lê. A mesa caía no ícone genérico e o ícone do arrasto saía vazio (`drag_icon` devolvia `None`): o arrasto do Wayland começava **sem ícone**, então nada acompanhava o mouse.

- **Leitor de XPM próprio** (`mide::xpm`, `src/applications/xpm.rs`): lê o XPM 3 (cores `#RGB`/`#RRGGBB`/16 bits, `None` transparente, alguns nomes do X11, vários caracteres por pixel, comentários) e grava um PNG no cache (`$XDG_CACHE_HOME/mide/icons/xpm-<hash>.png`, refeito quando o XPM muda). `Labels` (o nome e o ícone dos atalhos `.desktop`, usado pela mesa e pelo Arquivos) troca o XPM por esse PNG.
- **Ícone do arrasto nunca vazio:** na mesa, o mesmo ícone mostrado, com o genérico como reserva; no Arquivos, um atalho `.desktop` arrastado leva o ícone do app (antes, o genérico de arquivo).
- **Compositor (DRM):** a decisão "só o cursor mexeu, basta mover o cursor da placa" virou a função `only_cursor_moved` (com teste de unidade) e passou a considerar também o ícone de arrasto presente (`state.dnd_icon`): com ele, cada movimento desenha um quadro. Antes isso já valia pela pega do ponteiro (`is_grabbed`), agora fica explícito.
- Fica para depois: o launcher e a dock (lista de apps do mide-ui) ainda não leem XPM; a conversão teria de ir para o mide-ui.

## Área de trabalho: o próprio ícone segue o arrasto (2026-10-27)

Pedido do usuário: o arrasto levava um "fantasma" (cópia transparente) e o ícone ficava no lugar. Agora o ícone arrastado sai do lugar e o que segue o ponteiro é ele, opaco, com o nome na cápsula de escolhido (e a contagem com vários), preso ao ponteiro no ponto onde foi apertado (sem pulo). Se o arrasto termina fora da mesa (outro app) ou é cancelado, o ícone volta ao lugar 350 ms depois do fim (o "soltou aqui" pode chegar um pouco depois do fim do arrasto).

## Arrastar a janela maximizada restaura sob o ponteiro, igual no X11 e no Wayland (A27, 2026-10-27)

Bug do usuário na sessão de verdade com o Zed, o Eclipse e o VS Code: maximizados, ao arrastar para baixo a janela pulava para a direita e o ponteiro ficava grudado no canto de cima à esquerda (perto do botão de fechar). **Causa:** esses apps lembram que estavam maximizados e pedem para maximizar **antes do primeiro quadro**; o mide guardava o "tamanho de antes" de uma janela que ainda não tinha tamanho (0x0). Ao arrastar, o desencaixe pedia 0x0 (o app escolhe o tamanho) e calculava a posição com largura 0, então o canto esquerdo da janela ia para o ponteiro. Além disso, a conta usava o tamanho pedido, não o que o app de fato mandava, e mudava a janela de lugar antes de o app responder (um quadro com a janela grande no lugar errado; nos apps X11, que demoram, por mais tempo).

- **Tamanho de antes só de verdade:** maximizar/encaixar sem tamanho ainda (antes do primeiro quadro) não guarda 0x0. Sem tamanho de antes, o desencaixe e o "restaurar" usam 2/3 do tamanho de agora (o restaurar, no meio da área útil), em vez de deixar o app escolher (apps X11 pelo satellite ficavam do tamanho da tela).
- **Proporção do ponteiro mantida até o fim:** ao desencaixar, o arrasto guarda a fração da largura onde o ponteiro pegou (`MoveGrab::fraction`). Até o app responder, a janela segue o ponteiro no tamanho que tem, com o ponteiro na mesma fração (sem pulo); no quadro com o tamanho novo (`fix_unsnapped_drag`, chamado no `commit`), ela é posta sob o ponteiro na mesma fração e na mesma altura a partir do topo (no máximo metade da janela). Vale também se o botão já foi solto (app lento) e se o app escolheu outro tamanho; soltar sobre uma zona de encaixe antes da resposta continua encaixando.
- **Igual para todos:** barra do mide (decoração do servidor), apps Wayland com barra própria (`xdg_toplevel.move`) e apps X11 pelo `xwayland-satellite` (`_NET_WM_MOVERESIZE` vira `move`) passam pelo mesmo `MoveGrab`, desencaixe e encaixe pelo topo.
- **Redimensionar pedido pelo app** (`xdg_toplevel.resize`, também o `_NET_WM_MOVERESIZE` de borda dos apps X11): antes ignorado; agora começa o mesmo redimensionamento das bordas do mide. Pedidos de mover/redimensionar que chegam com o botão já solto são ignorados (a janela não fica presa ao ponteiro).
- Testes: modos novos no `examples/mide-janela-teste` (`csd [max] [lento] [propria]`, `ssd-max`), app X11 de teste `tests/x11-janela.py` (python3-xlib) e a seção `restaurar-arrastando` da bateria.
- Diferenças X11×Wayland encontradas que ficam (registradas em ANNOTATIONS): o `xwayland-satellite` instalado (add2795) não repassa o `_NET_WM_STATE` de maximizar (duplo clique na barra própria de um app X11 não maximiza; o mide não recebe o pedido), e janelas que pedem "sem decoração" (X11 pelas dicas do Motif e Wayland pelo `xdg-decoration`) ganham a barra do mide mesmo assim (decisão antiga: sempre decoração do servidor), o que pode dar barra dupla em apps com barra própria.

## Janela maximizada no monitor externo não pula mais para a tela principal (2026-10-27)

Bug do usuário: abrir um app (Terminal, Configurações) puxava o Zed, maximizado no monitor externo, para a tela do notebook. O `fit_windows_to_area` (chamado quando a área reservada por barra/dock muda) reposicionava toda janela maximizada na área útil da tela **principal**. Agora cada janela usa a área útil da tela onde está o centro dela. O mesmo vale para o limite de cima ao arrastar uma janela e no restaurar arrastando (A27): a área da tela sob o ponteiro.
## Aviso de apresentação para os apps (`wp_presentation`, 2026-10-27)

Queixa do usuário na sessão de verdade (DRM, Intel): a rolagem das conversas do WhatsApp Web no Google Chrome (nativo no Wayland) engasgava, e no Cinnamon/X11 não. O `chrome://gpu` mostrava tudo acelerado. Causa provável: o mide não oferecia o `wp_presentation` (presentation-time), o protocolo pelo qual o compositor avisa cada app de quando o quadro dele apareceu na tela. O Chrome usa esse aviso para alinhar o relógio de quadros dele ao vblank da tela; sem ele, segue um relógio próprio que escorrega em relação à tela e a rolagem perde ou repete quadros.

- `src/compositor/presentation.rs`: o global `wp_presentation` (versão 2, relógio monotônico) e o recolhimento dos pedidos de aviso das superfícies que estão em cada tela no quadro (janelas e popups pela tela principal delas, camadas e popups delas, tela de bloqueio, ícone de arrasto, cursor do app). Janelas fora de todas as telas e minimizadas têm os pedidos descartados na hora (`discarded`), para o app não esperar um aviso que não viria.
- DRM: os pedidos vão junto com o quadro entregue ao kernel (dado do `queue_buffer` do `GbmBufferedSurface`) e saem como `presented` no vblank daquele quadro, com a hora da troca de página do kernel (monotônica; a de tempo real, de drivers antigos, é convertida), a frequência da tela, o número do vblank e as marcas `vsync`, `hw_clock` e `hw_completion`. Quadro que não chega à tela (tela refeita, voltando da suspensão, erro, tela desligada) é descartado.
- Backend sem tela e winit: o quadro conta como apresentado ao fim do desenho, com a frequência do modo da tela e um contador próprio.
- Avisos de quadro (`frame`): cada janela passa a receber o aviso no ritmo da tela principal dela (a primeira que ela toca), em vez do ritmo de todas as telas somadas; janela fora de todas as telas continua recebendo a cada quadro (não para). O momento do aviso continua logo depois de entregar o quadro (como no anvil e no niri): com o quadro anterior esperando o vblank, o próximo só é desenhado no vblank, então os apps ficam no ritmo da tela.
- Exemplo `mide-presentation-teste` (janela que redesenha a cada `frame` e pede o aviso em cada commit, como o Chrome) e seção `apresentacao` da bateria.

## Janelas voltam ao monitor que volta, e o monitor que pisca ao acordar não as tira de lá (2026-10-27)

Bug do usuário na sessão DRM (notebook eDP-1 + monitor HDMI-A-1 2560x1440 em (1920, 0)): depois de as telas apagarem por inatividade, ao acender o log mostrava "monitor HDMI-A-1: ligado", "tela HDMI-A-1 desligada", "tela HDMI-A-1 saiu" e, ~1 s depois, a tela de volta. As janelas do monitor (o Zed maximizado) iam para o notebook e ficavam lá.

- **Causa:** ao sair do DPMS, monitores HDMI/DP derrubam o sinal de "conectado" (HPD) por um instante. O kernel avisa pelo udev, o `refresh_heads` do DRM via o conector desconectado e tirava a tela na hora; o `outputs::place` levava as janelas dela para a principal e, quando a tela voltava, ninguém as devolvia.
- **Folga ao sumir** (`outputs::presence`, `UNPLUG_GRACE` = 3 s): monitor que a placa não mostra mais conectado continua como tela (sem desenhar nele) por 3 s; se volta nesse tempo, a tela é só recomeçada (estado do CRTC, buffers e cursor) e nada muda nas janelas. Com as telas apagadas a tela nunca sai (a conta recomeça ao acender). Um relógio olha de novo quando a folga acaba. Tela desligada nas Configurações continua saindo na hora.
- **Janelas voltam à tela delas, como no macOS:** quando uma tela sai, o mide guarda para cada janela dela o nome da tela, a posição em relação ao canto e o jeito que estava (solta, maximizada ou numa parte, em frações da área útil). Maximizada vai maximizada para a principal e encaixada vai para a mesma parte da principal. Quando uma tela com o mesmo nome volta (a qualquer tempo, enquanto a janela existir), a janela volta ao lugar e ao estado de antes, se ninguém a mexeu: solta continua onde o mide a pôs, maximizada continua maximizada, encaixada continua encaixada; restaurar (desmaximizar) ou "Mover para outra tela" esquecem a origem. Minimizada espera.
- Autoteste: `unplug HEADLESS-N`/`plug HEADLESS-N` fingem o monitor virtual desconectado/conectado (com a mesma folga). Seção `40-monitores-voltar` da bateria e testes de unidade em `outputs.rs`.

## Som com as saídas de verdade e rede cabeada na barra (2026-10-27)

Dois bugs do usuário na sessão de verdade (notebook Acer com Intel Alder Lake, placa SOF `skl_hda_dsp_generic`, PipeWire + wireplumber, NetworkManager):

- **Som:** o painel de som listava quatro saídas iguais ("Alder Lake PCH-P High Definition…", o nome da placa cortado) e não mostrava o alto-falante. Causa: a lista vinha dos nós do `wpctl status` do perfil ativo; nessa placa (UCM), "Speaker" e "Headphones" ficam em perfis diferentes, e o wireplumber escolhia o de maior prioridade (o dos fones) mesmo sem fone ligado. Agora a lista é a das **portas das placas em todos os perfis** (`src/platform/audio.rs`, lido do `pactl -f json list cards/sinks/sources`): "Alto-falantes", "Fones de ouvido", cada HDMI com o nome do monitor quando o PipeWire sabe (`device.product.name` da porta, do ELD: "DELL U2717D", com "HDMI / DisplayPort 1" embaixo), microfones ("Microfone digital", "Microfone estéreo"); sem o nome da placa (só como detalhe quando há mais de uma placa); USB e Bluetooth com o nome do aparelho; saídas virtuais (sem placa) com o nome delas; as portas sem nada ligado ("not available") somem. Cada linha tem o ícone do tipo (alto-falante, fones, monitor, microfone, Bluetooth). Escolher uma porta de outro perfil troca o perfil da placa (`pactl set-card-profile`), espera o nó novo aparecer e define porta e padrão (`set-sink-port`/`set-default-sink`, ou os de entrada). Sem `pactl` com JSON, a lista volta ao `wpctl status` de antes.
- **Acompanhar o conector, como no Mac:** a barra (só ela, para não brigar com as Configurações) compara cada leitura com a anterior: fone ligado (a porta passa a "available") vira a saída; se o padrão aponta para um conector sem nada ligado por duas leituras seguidas (fone tirado, ou o perfil dos fones ativo sem fone, o caso do usuário), volta ao melhor que sobrou (fones ligados, senão os alto-falantes). Nada muda nos 5 s seguintes a uma escolha (a troca de perfil tira o nó por um instante) e cada aparelho é tentado no máximo uma vez a cada 30 s. O wireplumber dessa placa não faz isso sozinho (os dois perfis ficam "disponíveis" com ou sem fone).
- **Painel de som da barra:** seção "Entrada" com os microfones (quando há mais de um), além da "Saída". **Configurações → Som:** as mesmas listas, com o detalhe (conector/placa) à direita; volume de entrada pelo `pactl`.
- **Rede:** com cabo e Wi-Fi conectados, a barra só mostrava o Wi-Fi. Agora (`src/platform/network.rs`) o mide lê as placas cabeadas do `nmcli device` (sem Docker, pontes, veth, lo, p2p, VPN e as não gerenciadas) e a conexão principal pela rota padrão de menor métrica (`ip route show default`). Quando a internet sai pelo cabo, o ícone da barra é o de rede cabeada (‹···›); senão, o do Wi-Fi. O painel de rede ganhou a seção "Rede cabeada" (Ethernet, conectado e o endereço IP) e o link "Configurações de rede…". **Configurações → Rede** (nova, abaixo do Wi-Fi; também no buscador): Ethernet e Wi-Fi com o estado e qual é a principal, e os dados da conexão cabeada (nome, interface, endereço).
- **Testes sem mexer no sistema:** o `MIDE_SYSTEM_DRY_RUN` simula a placa SOF real (saídas reais do `pactl` guardadas em `src/platform/testdata/`), com perfil e padrão mudando ao escolher; `MIDE_SYSTEM_DRY_RUN_HEADPHONES=1` liga um fone; a rede cabeada simulada está sempre conectada e `MIDE_SYSTEM_DRY_RUN_WIRED=1` a torna a principal.

## Cor da barra superior segue o que está atrás dela, na hora (2026-10-27)

Pedido do usuário: a barra do Tahoe (sem fundo) trocava letras e ícones entre claro e escuro só pelo papel de parede e só quando se redesenhava por outro motivo ("atraso, ou precisa mexer a janela"). Decisão do usuário: sem vidro líquido. Agora o compositor (`src/compositor/bar_tone.rs`, `render.rs::measure_bar_tone`, `blur.rs::region_luma`) mede o brilho médio do que é desenhado atrás da barra, só quando esse fundo muda (assinatura do vidro + geração do papel de parede, no máximo a cada 120 ms), com histerese (escuro abaixo de 128, claro acima de 156). A barra lê o tom na pergunta que já faz ao compositor (`launcher state`, segunda linha `tone dark|light`) e troca as cores em 200 ms (de uma vez sem "Transições suaves"); sem compositor novo, volta ao papel de parede. Com `[bar] background` a cor continua vindo do tema. Seção `41-barra-tom` da bateria. Atrás da barra só ficam papel de parede, launcher e camadas: janelas maximizadas param abaixo dela (zona exclusiva).

## Barras de rolagem como as do macOS (2026-10-27)

Pedido do usuário (foto das Configurações): a pílula azul da barra lateral encostava na barra de rolagem à direita. No mide-ui (commit `a4e35fc`), todas as áreas que rolam do kit (`scroll_area`/`page`/`scroll_area_showing`, barra lateral, área de texto, seletores) passaram a ter a barra **por cima do conteúdo**, sem reservar lugar: fina (6 pt) ao rolar ou com o ponteiro perto da borda, grossa (10 pt, com trilho leve) com o ponteiro em cima ou arrastando (continua arrastável e clicável no trilho), e some esmaecendo 1 s depois do último movimento (`motion::SCROLLBAR_HOLD`/`SCROLLBAR_FADE`; sem "Transições suaves", de uma vez). Conteúdo que cabe não mostra barra. As pílulas da barra lateral ficam com a mesma margem dos dois lados. `[appearance] scrollbars = "always"` deixa a barra sempre à mostra (ponto de acessibilidade, ainda sem tela). Conferido por quadro nas Configurações (sem barra parada, barra ao rolar, grossa com o ponteiro, sumida depois) e nas seções `configuracoes` e `vidro` da bateria. Barras desenhadas pelos próprios apps (Writer, Terminal) não mudaram.

## Diagnóstico do congelamento (2026-10-27)
- Causa achada no hardware: o worker `i915_hpd_poll_init_work` do driver Intel (Kaby Lake) monopolizava a CPU ao consultar portas HDMI/DP desconectadas. Correção aplicada pelo usuário: `drm_kms_helper.poll=0` no GRUB (depende de reinício; confirmado no kernel atual).
- `snap.snapd-desktop-integration` (reiniciava sem parar porque o `xwayland-satellite` não está instalado) desativado no serviço do usuário (`systemctl --user mask`).
- Vigia do laço do compositor (`src/compositor/watchdog.rs`): registra no log `laço do compositor parado há X s (fase: …)` quando o laço fica mais de 1,5 s sem voltar, para localizar o próximo travamento.
- Ainda não resolvido: travamento intermitente (relatado após troca de papel de parede por outro testador também). Aguardando o log do vigia na próxima ocorrência.
# Área de transferência de arquivos entre Arquivos e Mesa (2026-10-28)

Arquivos e Mesa publicam a seleção de arquivos no compositor, que oferece `text/uri-list`, `text/plain`, `x-special/gnome-copied-files` e `application/x-kde-cutselection`. Assim, outros aplicativos Wayland recebem endereços de arquivos e os que entendem os formatos GNOME/KDE também recebem a intenção de recorte. Colar entre Arquivos e Mesa copia ou move conforme a seleção; movimentos concluídos saem da área de transferência e o Arquivos pode desfazê-los. A Mesa ganhou Recortar e Ctrl+X. Se o canal de controle não estiver disponível, cópia e recorte ainda publicam a lista simples de endereços.

# Unidades removíveis na Mesa e proteção contra exclusão (2026-10-28, versão 0.10.1)

A Mesa agora detecta partições removíveis desmontadas pelo `lsblk` (incluindo volumes USB), mostra o rótulo do volume e tenta montá-lo com UDisks quando aberto. Unidades mantêm o menu próprio de abrir/ejetar; não aparecem as ações Copiar, Recortar ou Mover para a Lixeira, e o teclado também bloqueia essas operações. Confirmei no ambiente de desenvolvimento um disco USB `/dev/sdb` com partição exFAT `/dev/sdb1` sem montagem: essa era a razão para não aparecer com a leitura anterior, restrita a pontos de montagem. A consulta ao daemon UDisks não está disponível neste ambiente isolado, então o ato de montar depende de validação numa sessão do mide.

## Diagnóstico e instalação das unidades removíveis (versão 0.10.2)

As instruções de instalação incluem `util-linux` e `udisks2`; `data/mide-check` verifica `lsblk`, `udisksctl` e a conexão com o daemon UDisks, indicando quando volumes desmontados não poderão ser montados.

## Controles de mídia e estado do recorte (2026-10-28)

- A barra superior consulta os players MPRIS ativos na sessão, prioriza o que está tocando e mostra um ícone de música; o painel envia comandos Previous, PlayPause e Next. Assim Spotify, VLC e navegadores que publicam mídia pelo MPRIS funcionam sem integração específica com cada serviço.
- Os menus de contexto da Mesa e do Arquivos mostram apenas “Copiar” e “Recortar”. Na Mesa, os itens recortados aparecem com 48% de opacidade enquanto aguardam a colagem.
- Unidade externa conectada durante a revisão: `/dev/sdb1`, exFAT, USB, sem ponto de montagem. A detecção está coberta por teste; o ambiente de execução isolado não disponibiliza a sessão Wayland nem o serviço D-Bus do UDisks para confirmar a exibição/montagem real.

## Tocando Agora alinhado e controles rápidos na barra (2026-10-28, v0.10.5)

- O painel de mídia ganhou símbolos desenhados em vetor (anterior, tocar, pausar, parar, próxima, aleatório, repetir e repetir faixa) no lugar dos caracteres de texto, que saíam desalinhados. Aleatório e Repetir, que se sobrepunham, viraram duas cápsulas lado a lado com ícone e nome centrados, azuis quando ligadas; o nome do Repetir diz o modo (Repetir, Repetir lista, Repetir faixa).
- Na barra, ao lado da nota (que abre o painel), aparecem anterior, tocar/pausar e próxima, que mandam o comando direto ao player sem abrir o painel (pedido do usuário com a foto). Botões que o player não aceita ficam apagados.
- Teste: `tests/apps/mpris-teste.py` é um player falso que anota os comandos recebidos; a seção `42-barra-midia` da bateria confere os três controles rápidos e a abertura do painel. Conferido em quadro a 1366x768 e em escala 1,5.
- (v0.10.6) A nota e os três controles rápidos ficam numa cápsula leve (fundo e contorno finos na cor do texto da barra), para parecerem um grupo só; com o painel aberto, a nota ganha uma pílula dentro da cápsula (pedido do usuário com foto).
- (v0.10.7) O vidro que o compositor põe atrás do item aberto da barra segue a pílula da nota, sem passar da cápsula. Itens recortados ficam meio transparentes no Arquivos em todas as visualizações (ícones, lista e colunas), lendo do compositor o que está recortado em qualquer app (a Mesa e outras janelas), com o recorte local como reserva; o véu (`veil`) somava a rolagem duas vezes e caía fora da linha. Na Mesa já funcionava, mas depende do compositor novo (`files-copy`): quem atualiza só o shell precisa reiniciar o compositor.

## Tradução da interface: a base (I1, 2026-10-28, v0.10.8)

- O mide-ui ganhou o motor de tradução (`kit::i18n`): catálogos no formato do gettext (`.po`, lidos por um leitor próprio, sem crate), idioma da sessão (`MIDE_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`, `LANGUAGE`) com o inglês como base, plural por idioma (`trn`), contexto (`trc`) e a macro `tr!` com `{nome}`. As dicas dos botões (`ui.tooltip`) passam pela tradução.
- No mide: `src/i18n.rs` com a macro `mide::tr!`, e os catálogos em `locales/pt_BR/<área>.po` (um por área, juntados pelo `build.rs`; arquivo novo entra sozinho). O teste `todo_texto_tem_traducao_pt_br` falha se algum texto passado a `tr!`/`trn`/`trc` não tiver tradução para o pt-BR.
- A bateria roda com `MIDE_LANG=pt_BR` (as coordenadas dependem do tamanho dos textos).
- Próximo: migrar os textos de cada programa para o inglês com `tr!` e o pt-BR no catálogo da área, e as dicas (I2) em todo botão só de ícone.

## Interface em inglês com tradução pt-BR e dicas (I1/I2, 2026-10-28, v0.10.9)

- Cerca de 2.100 textos da interface passaram para o inglês no código, com a tradução pt-BR nos catálogos `locales/pt_BR/` (common, settings, files, shell, compositor, capture, system, calculator, writer, code, terminal) e no `locales/pt_BR.po` do mide-ui: Configurações, Arquivos, Mesa, barra, dock, launcher, buscador, notificações, bloqueio, Sobre, compositor, captura e editor, instalador, senha de administrador, seletor, Player, Calculadora (com 140 unidades e 155 moedas), Writer, Code e Terminal, e os textos do próprio kit (seletor de arquivos, menu Janela, mídia, tamanhos, datas e tipos de arquivo).
- Nomes que ficam gravados viraram chaves internas, com o nome exibido traduzido à parte: estilos de parágrafo do Writer, temas e perfil padrão do Terminal, grupos de atalhos, itens da barra, cores de destaque, sons de alerta, categorias de apps padrão, unidades e moedas da Calculadora (as Notas continuam entendendo "polegadas" e "dólares"). A busca das Configurações e do buscador acha pelo nome traduzido e pelo inglês.
- Dicas (I2): ícones da direita da barra superior (camada `mide-bar-tip`), nome do app sobre o ícone da dock (`mide-dock-tip`, também Launchpad, Downloads e Lixeira), botões fechar/minimizar/maximizar desenhados pelo compositor, e os botões só de ícone dos apps (muitos passaram a `tool_group`).
- Testes: `todo_texto_tem_traducao_pt_br` (todo `tr!`/`trn`/`trc` com tradução), `mesma_chave_mesma_traducao` (o mesmo texto não tem traduções diferentes entre as áreas; o sentido diferente usa `trc`), e testes das tabelas traduzidas nas Configurações e na Calculadora. A bateria copia o `user-dirs.dirs` da máquina (as pastas do usuário vêm do xdg-user-dirs, como na sessão).
- Ficam em português por enquanto: as pastas "Capturas de tela" e "Gravações de tela" (os testes procuram esses caminhos; trocar junto com eles), as pastas de dados da Calculadora (pedem migração), a gramática das Notas, o formato de números e datas (parte 3 do I1), o menu Janela e o nome do app na barra vindo do `.desktop` (`Name[pt_BR]`).
- Falhas antigas da bateria, conferidas na v0.10.7 (antes da tradução): Calculadora 1 a 4 (coordenadas de antes do redesenho no Tahoe), seletor pelo portal (27), carrossel da pasta do launcher, ocultar inteligente da dock, popup de painel de terceiros e menu global de app GTK (12).

## Bateria verde de novo (2026-10-28, v0.10.10)

- A bateria inteira (46 seções) passa sem falhas. As falhas antigas eram, em quase tudo, testes velhos: coordenadas da Calculadora de antes do visual Tahoe, do seletor de arquivos pelo portal, a pasta do carrossel do launcher noutra página, o Terminal sem a barra do compositor no ocultar inteligente, e o app GTK parado 25 s esperando o portal no barramento de teste.
- Bugs de verdade corrigidos: a dock com ocultar inteligente nascia escondida e só voltava depois de uma janela passar por cima; no seletor de arquivos do mide-ui, com muitos lugares a barra lateral empurrava os botões para fora da janela (agora ela rola na altura da lista).
- Instabilidade corrigida: com a máquina carregada a primeira janela nascia antes da barra (28 pt acima) e os cliques erravam; o `tests/scenario.sh` abre os apps só depois da barra existir. A seção do seletor espera a dock (o seletor é centrado na área útil uma vez só).

## Rede de segurança na volta da suspensão (2026-10-28, v0.10.11)

- O notebook do usuário congelou depois de uma suspensão (20:13): o log do mide parou com a tela bloqueada e nem o aviso de volta do logind ("acordou") chegou. Sem o registro do kernel não dá para provar a causa, mas havia uma fragilidade real: depois de entregar um quadro, cada tela só desenha de novo quando chega o vblank dele; se o aviso se perde na suspensão, a única saída era o aviso do logind.
- Agora, a cada meio segundo, o backend DRM confere: (1) a volta da suspensão pelo relógio (o tempo suspenso conta no `CLOCK_BOOTTIME` e não no `CLOCK_MONOTONIC`), sem depender do logind; (2) tela esperando o vblank há mais de 1 s: o estado dela é refeito e o desenho recomeça (com aviso no log, para achar a causa se voltar a acontecer).

## Suspensão sem congelar e vblank perdido de verdade recuperado (2026-10-28, v0.10.12)

- **Inibidor do sono, como no GNOME e no KDE:** a thread do logind segura um `Inhibit("sleep", "mide", "Lock the screen before suspending", "delay")`. No `PrepareForSleep(true)`, o mide bloqueia a tela e pede um quadro; o inibidor só é solto quando o quadro com a tela de bloqueio chegou ao monitor (o vblank dele, em cada tela), ou depois de 1,8 s no laço e 2 s na própria thread (mesmo com o laço parado, a suspensão nunca fica presa). Na volta, o inibidor é pego de novo. Lógica em `src/compositor/sleep.rs`, com testes de unidade.
- **Sem quadros para a placa enquanto dorme:** entre a tela de bloqueio entregue e a volta (aviso do logind, relógio, ou 10 s de relógio monotônico sem aviso, para uma suspensão que não aconteceu), o backend DRM não manda troca de página nem move o cursor da placa; na volta, as telas recomeçam e desenham. Suspensão cancelada: o `PrepareForSleep(false)` chega logo e tudo volta.
- **O "recomeçar a tela" da v0.10.11 não funcionava:** o `reset_buffers` não esquece o quadro em voo do `GbmBufferedSurface`, e com ele existindo o `queue_buffer` só enfileira o próximo, sem mandá-lo à placa (e devolve `Ok`). Agora o quadro em voo é dado por apresentado (`frame_submitted`) antes de recomeçar, no vblank perdido, na volta da suspensão e ao acender a tela. Log: "tela X: vblank não chegou (N s depois de entregar o quadro); recomeçando a tela".
- **Tela parada "do nada" (Dell, sem suspender):** quando a entrega do quadro à placa falhava (`page_flip` recusado), o quadro ficava pedido sem nenhuma tela esperando vblank, e o `wake` não avisava mais o laço (já havia pedido): só algo de fora (a volta da suspensão) chamava o desenho. Agora o `wake` avisa de novo nesse caso (`render_stalled`) e o relógio das telas tenta a cada meio segundo; o aviso "falha ao entregar o quadro" sai no máximo a cada 5 s.
- **A parada de 18 s depois da volta das 22:11 não era do laço:** o vigia e o laço estavam congelados pelo kernel (suspensão), e o relógio monotônico conta o tempo em que os aparelhos suspendem e voltam. O vigia agora percebe que ele mesmo ficou parado e só registra "o processo ficou congelado N s (suspensão)". Fases novas no vigia: clientes, cliente novo, enviando aos clientes, bloqueio e tempo sem uso, vblank, desenho pedido, relógio das telas, entrada, udev, sessão, logind, canal de controle; o canal de controle ganhou limite de escrita (500 ms).
- **Menu aberto e bloqueio:** ao bloquear, os menus da barra e da dock (como a confirmação do botão de ligar) fecham; com a tela bloqueada, nenhuma camada que exige o teclado nem janela nova tira o teclado da tela de bloqueio. Dois cenários novos na seção `bloqueio`.

## Repetição de tecla segurada (2026-10-28, v0.10.13)

- Pedido do usuário: um toque um pouco mais longo repetia a letra (a repetição começava em 200 ms). Agora a espera padrão é 600 ms (25 repetições por segundo), e as duas ficam em Configurações → Teclado (`[keyboard] repeat_delay`/`repeat_rate`), valendo na hora para todos os apps (o compositor manda o `repeat_info` novo). Testes na seção `atalhos` (padrão e escolha) e coordenadas da página Teclado ajustadas na seção `configuracoes`.

## Dica da dock com uma camada só (2026-10-28, v0.10.14)

- Os dois congelamentos do notebook do usuário em 2026-10-28 (sessão na v0.10.10) vieram logo depois de rajadas de camadas `mide-dock-tip` criadas e destruídas (uma por ícone, várias por segundo). A causa de fundo (quadro recusado pela placa sem nova tentativa) foi corrigida no compositor na v0.10.12; a dica da dock deixa de provocar: a camada é criada uma vez, com largura fixa (a dock com folga), e reaproveitada (troca o texto e o lugar; esconder = quadro transparente). Teste na seção `dock`: passear por vários ícones cria uma camada só. Vale pelo `mide-update` sem `--all` (só a dock reinicia).

## Menu global com o LibreOffice e saída de segurança (2026-10-28, v0.10.15)

- Relato de um amigo do usuário no Slackware: alguns programas perdiam o menu por causa do menu global, e o menu global não cobria os menus reais (citado o LibreOffice). Reproduzido no mide de teste com o LibreOffice 25.2:
  - **Wayland (VCL GTK 3, pelo `gtk_shell1`):** os títulos apareciam na barra, mas o menu Arquivo abria **vazio**. O LibreOffice publica uns 80 grupos no `org.gtk.Menus` (um por submenu) e a barra lia no máximo 64, numa pilha que deixava o Arquivo (o primeiro) para o fim. A leitura agora é por nível, em lotes de 16 grupos por chamada, até 1024.
  - **X11 pelo `xwayland-satellite` (VCL GTK 3):** o pior caso. O LibreOffice vê o `com.canonical.AppMenu.Registrar` no barramento, **tira a barra de menus da janela** e só publica o menu nas propriedades `_GTK_*` da janela X, que a barra não lia: o usuário ficava só com o menu padrão do mide (Arquivo, Editar, Janela). A barra agora lê essas propriedades no display do satellite (`mide::xmenu`, com o `x11rb`): acha a janela X pelo título e pelo `WM_CLASS` e usa, nesta ordem, o registro pelo número da janela X, as propriedades `_GTK_*` e as `_KDE_NET_WM_APPMENU_*`.
  - **X11 com o VCL Qt 6 (dbusmenu pelo registrar):** o menu registrado não era lido: a barra lia o `GetLayout` como `(uv)` e os apps de verdade mandam `(u(ia{sv}av))` ("Signature mismatch"). Valia para todo app com dbusmenu (Konsole, Chrome, VS Code...); só os apps do próprio mide-ui, que mandam `(uv)`, funcionavam. O mide-ui agora lê a resposta como estrutura, com o tipo que vier.
- Pelo protocolo, para qualquer app: `submenu-action` do GMenuModel (o estado vai a `true` antes de ler e abrir o menu, para ele e para os submenus de dentro, e volta a `false` ao fechar, como o `GtkMenuTracker`); no dbusmenu, `AboutToShow` também nos submenus que vierem vazios com `children-display = submenu`. Várias janelas do mesmo processo: X11 pela janela X; Wayland pela superfície; e o título da janela em foco passou a contar como troca de foco (dois documentos do mesmo app). Sem registro pelo processo, o registro é procurado também pelos outros nomes do programa: o `Exec` do `.desktop` (achado pelo id ou `StartupWMClass`), o arquivo de verdade por trás dele (`libreoffice` → `soffice`, processo `soffice.bin`), sufixos `.bin`/`-bin` e o começo do `app_id` antes do "-".
- **Saída de segurança:** Configurações → Barra superior → "Mostrar os menus dos apps na barra superior" (`[bar] app_menus`, ligado por padrão). Desligado, a barra solta o nome do registrar (o LibreOffice e os apps Qt/Electron no X11 mantêm o menu na janela), o compositor anuncia capacidade 0 no `gtk_shell1` (o GTK põe `gtk-shell-shows-menubar` em falso e mostra a barra de menus da janela; os apps GTK já abertos recebem o aviso no `reload`) e não passa menu nenhum à barra.
- **Log para diagnóstico:** "menu de X ainda não lido (...): motivo; tentando de novo" na primeira falha (o app pode publicar o menu antes de preenchê-lo) e "menu de X não lido (...): motivo" (aviso) se a nova tentativa falhar; ao abrir um menu, "menu Arquivo de X: N itens (...)" ou o aviso de que veio vazio.
- Conferido no mide de teste: LibreOffice Writer e Calc (GTK 3 no Wayland, GTK 3 no X11, Qt 6 no X11; Writer e Calc no mesmo processo trocando de menu pelo foco; clique em Arquivo → Novo › Documento de texto abre a janela nova), Mousepad (GTK 3, Wayland e X11), Konsole (Qt 6/KF6, Wayland e X11), Google Chrome (X11), VS Code (X11, com a barra de título nativa; com a barra própria do VS Code o menu publicado é vazio e o menu fica dentro da janela) e GIMP 3 (não publica menu global: fica com o dele na janela). Não instalados: gedit, gnome-text-editor (GTK 4), Inkscape. O Firefox não publica menu global.
- Testes: seção nova `43-menu-libreoffice` (Wayland, X11 e a opção desligada; pula sem o LibreOffice), interruptor na seção `configuracoes`, testes de unidade do `gmenu` (barra como a do LibreOffice e seção em ciclo) e do `appmenu` do mide-ui (submenu preguiçoso, menu pela janela, `soffice.bin`).

## Tela cheia como no Mac (B31, 2026-10-28, v0.10.16)

- Pedido do usuário: o botão verde da barra de título entra em tela cheia, como no Mac; o duplo clique na barra e o arrasto até a barra superior continuam maximizando. ⌥+clique (Alt) no verde também maximiza, como o ⌥ no Mac, e a dica do verde diz "Entrar em tela cheia", "Sair da tela cheia" ou "Maximizar" (com o ⌥ apertado).
- Entra e sai também pelo ⌃⌘F (Ctrl+Super+F, na lista de atalhos das Configurações como "Entrar ou sair da tela cheia"), pelo item "Entrar/Sair da tela cheia" do menu Janela (na barra e no menu dos apps do mide-ui) e pelo próprio app: o compositor agora atende o `xdg_toplevel.set_fullscreen`/`unset_fullscreen` (F11 dos navegadores e do VLC, jogos; o `xwayland-satellite` repassa o dos apps X11 pelo mesmo pedido), também antes do primeiro quadro. Esc não sai (é do app).
- A janela ocupa o monitor inteiro dela (ou o que o app pedir), sem a barra do mide e com o estado `Fullscreen`, com a mesma transição de zoom do maximizar (desliga com as animações). A barra superior, a dock e as barras de terceiros somem dessa tela; notificações e o aviso de volume continuam. Ao sair, a janela volta ao lugar e ao tamanho de antes (maximizada volta maximizada, numa metade volta à metade). Em tela cheia, minimizar, arrastar e redimensionar não valem, como no Mac.
- Ponteiro parado na borda de cima (2 px, 0,3 s, ou empurrando contra ela) faz descer a barra superior, com fundo opaco, e logo abaixo a barra de título da janela (as luzes do mide, também nos apps de conteúdo inteiro, que escondem as luzes próprias em tela cheia). O vermelho fecha, o verde sai da tela cheia, o amarelo fica cinza; os menus da barra funcionam e a barra fica enquanto um menu dela está aberto. Tudo sobe quando o ponteiro sai.
- Decisões: a tela fica em tela cheia enquanto a janela de cima nela é a janela em tela cheia (diálogos dela não contam). Alt+Tab ou a dock para outra janela a põem por cima, com a barra e a dock de volta; voltar à janela em tela cheia esconde as duas de novo (o Mac troca de "espaço"; o mide não tem espaços). Com vários monitores, só o monitor da janela muda. Ficam para depois: espaços por app em tela cheia e duas janelas lado a lado em tela cheia.
- Testes: seção nova `44-tela-cheia` da bateria (21 cenários: verde, ⌃⌘F, pedido do app antes e depois do primeiro quadro, barra e dock escondidas, revelação no topo, botões da faixa, duplo clique e ⌥ maximizando, maximizada voltando maximizada, Alt+Tab, dois monitores, Terminal do mide-ui), com o `examples/mide-janela-teste cheia`. As seções 04, 07, 11 e 12 passaram a maximizar pelo verde com o Alt, e a 37 tem as linhas do menu Janela 24 px mais abaixo. Conferido em escala 1 e 1,5.

## ⌘Tab e cliques depois da tela cheia (2026-10-29, v0.10.17)

- Relato do usuário na sessão (v0.10.16, notebook, um monitor): "o command+tab não tá funcionando direito e às vezes clicar nas coisas falha". Reproduzido no mide de teste:
  - **⌘Tab no estilo Mac:** o alternador escolhia a janela ao soltar o **Tab**, com o ⌘ ainda apertado. No estilo Mac o ⌘ chega aos apps como Ctrl, e o alternador só esperava soltar o Alt ou o Super. Resultado: ⌘Tab, Tab nunca passava da segunda janela, e com três janelas só dava para trocar entre as duas de cima (no log, sempre "janela 2 de 3" seguida de "escolhida"). Agora o alternador também olha o ⌘ de verdade e só escolhe quando ele é solto.
  - **Clique sem mexer o ponteiro:** o botão vai para a superfície do último movimento do ponteiro. Quando o que está sob ele muda sem movimento (Alt+Tab ou a dock trazendo outra janela para a frente, a janela entrando ou saindo da tela cheia), um toque no touchpad parado ia para a janela de antes, ou para nenhuma (depois do verde, o ponteiro estava sobre a barra do mide e o foco era "nenhuma"). Agora o foco do ponteiro é refeito antes de cada clique e depois do Alt+Tab, da dock e da tela cheia.
- A geometria de volta da tela cheia estava certa: as saídas para (0, 28) 1920x985 eram de janelas sem a barra do mide (Firefox, LibreOffice pelo satellite, que entraram pelo F11/menu do app) e as para (0, 58) 1920x955 de janelas com a barra do mide (VS Code, que entrou pelo verde), as duas maximizadas. Ficou um teste de proteção.
- Testes: seção `44-tela-cheia` com 8 cenários novos (maximizada saindo com a barra revelada, escondida e revelada de novo, duas vezes; toque parado depois do verde e do Alt+Tab; ⌘Tab Tab chegando à terceira janela e soltar o ⌘ escolhendo) e o passo `tap` no autoteste (clique sem mover o ponteiro).

## Logs unificados para diagnóstico (v0.10.18)

- Os 25 executáveis do compositor e dos apps usam uma inicialização central em `mide::logging`, mantendo `RUST_LOG` e os filtros que cada programa já tinha. Cada evento vai ao journal/stderr e a `~/.local/state/mide/logs/mide.log` (ou `$XDG_STATE_HOME/mide/logs/mide.log`), com horário, nível, pid, nome do processo, alvo, thread e origem do código.
- O arquivo compartilhado usa `flock`, escrita serializada e rotação limitada (8 MiB mais três cópias), com diretório `0700`, arquivos `0600`, e sincronização de avisos/erros. Falha ao criar o arquivo não desativa a saída para o journal.
- Início, término normal, falhas de panic (com local e backtrace, sem mensagem potencialmente privada) e configuração atual dos efeitos no compositor são registrados. Configurações já registra cada efeito alterado.
- Novo binário `mide-logs`: últimas 300 linhas por padrão; `--errors`, `--search TEXTO` e `--all` percorrem também as rotações. No checkout, compile com `cargo build --release --bin mide-logs` e execute `target/release/mide-logs`. Documentação e limites: `docs/logs-e-diagnostico.md`.
- Privacidade: não se registram variáveis de ambiente completas, senhas, conteúdo de documentos ou texto do panic. O limite do processo que congela sem conseguir registrar está descrito no guia.

## Bateria de efeitos visuais (v0.10.19)

- Auditoria dos onze efeitos em `docs/testes-efeitos-visuais-2026-10-29.md`. Teste novo desliga cada chave em separado e confirma que nenhuma outra muda: 11/11. `cargo test --offline`: 530 passaram, zero falhas, cinco ignorados. `cargo test --bin mide`: 85 passaram.
- Inspecionadas as chamadas de renderização/animação de sombras, cantos, animações, lâmpada, desfoques, vidro, menus, transições e cursor. Os testes gráficos existentes estão mapeados por seção no relatório.
- A bateria de interface não terminou nesta máquina: os cenários ficaram sem avançar e o compositor reportou indisponibilidade de DRM/renderização e falhas de canal de controle; a tentativa restrita também não podia criar o barramento D-Bus privado. Isso não conta como falha nem como aprovação visual. Ainda falta validar os efeitos, um a um, na GPU Intel do Chromebook onde ocorre o congelamento.


## Relato do Chromebook sobre o cursor agitado (v0.10.20)

- O usuário relatou uma ocorrência de congelamento ao ativar `shake_cursor`. Após sair e entrar com o efeito desligado, reativou e usou por mais de 15 minutos sem repetição, com o carregador desconectado.
- O relatório de efeitos registra o caso como intermitente e inconclusivo. A associação com o cursor é uma pista; não houve reprodução na segunda ativação e ainda não há log do travamento para estabelecer causa. Para a próxima ocorrência, usar os registros do v0.10.18+ e correlacionar o horário com o journal do kernel.
# Atualização automática de Arquivos e mídia da barra (v0.10.21)

- O MIDE Files agora observa a pasta atual com `inotify` e atualiza a lista quando outro processo cria, move, altera ou termina de gravar um arquivo. Isso cobre gravações de tela e downloads sem exigir fechar e reabrir o app. A atualização manual também está disponível por F5 e no menu Visualizar.
- A barra superior deixa de mostrar o controle quando o último player MPRIS está parado ou quando não existe uma sessão ativa. Mantém o painel para reprodução e pausa, permitindo retomar a música.
- Testes: teste unitário confirma a notificação após fechar a gravação do arquivo; teste da barra cobre Playing, Paused e Stopped. Compilação e testes específicos registrados no commit.
- Investigação de congelamento: o usuário relata que o Chromebook não congelou desde que desativou o efeito de crescer o ponteiro ao agitá-lo. Isso reforça uma associação temporal, mas ainda não prova causalidade nem identifica falha de driver; a validação precisa continuar no Chromebook.

## Auditoria do cursor agitado e diagnóstico de quadros (v0.10.22)

- O usuário relatou também congelamentos no computador de um colega quando o efeito está ligado. A análise do fluxo identificou que, durante o crescimento, o cursor sai do plano de hardware e passa a ser composto pela cena GLES; a animação solicita quadros até a mola terminar. Essa é uma via plausível de pressão no driver Intel/DRM em telas 2K, mas o relato não veio com logs e ainda não identifica a causa.
- A mola não apresenta recursão, sincronização entre threads ou estado sem limite. O compositor já avisa quadros acima de 12 ms e vblank perdido; esses avisos agora registram se o cursor estava ampliado e sua escala. O log detalhado por quadro passou a TRACE, evitando gravação síncrona repetida em DEBUG. O cenário `14-vidro` continua lendo o detalhe usando TRACE.
- Testes: os seis testes unitários do efeito passaram; `cargo check --offline --bin mide` passou; `bash -n tests/ui/14-vidro.sh` e `git diff --check` passaram. A verificação gráfica no hardware do colega/Chromebook continua necessária.

## Cursor agitado no plano da placa (v0.10.23)

- O usuário confirmou no Chromebook: com o "aumentar o cursor ao agitar" desligado, a tela não congelou mais. Mudou a forma do efeito: o cursor crescido não sai mais do plano de cursor da placa. Para cada tamanho inteiro em pixels da animação, o mide reduz a imagem grande do tema no processador (média de amostras interpoladas; `cursor::scaled`) e a manda ao plano, como qualquer cursor; um relógio de 8 ms no backend DRM troca a imagem enquanto a mola anda, sem a cena compor quadro nenhum. Antes, durante a animação inteira, a tela era composta em GLES a cada vblank (com o recorte de tela inteira das telas internas), o caminho ligado aos congelamentos.
- O plano tem dois buffers alternados: a imagem nova é escrita no que a placa não está lendo.
- Sobre apps que desenham o próprio cursor (navegadores, VS Code, GTK), agitar cresce a seta do tema (antes, o cursor do app não crescia e a cena desenhava quadros à toa).
- A cena só volta a desenhar o cursor crescido quando o plano não serve (imagem maior que o plano, driver que recusa, `MIDE_SW_CURSOR=1`), como antes. `State::cursor_plane` diz se o cursor de todas as telas está no plano; com ele, `pointer_motion` e `Scene::moving` não pedem quadros pela agitada.
- Testes: teste de unidade da redução (tamanho e ponto quente); 86 testes do compositor; seção `14-vidro` (33 ok, com "ponteiro agitado cresce e volta sem saltos", no backend sem tela, que segue pela cena). O caminho do plano só roda no DRM: falta o usuário religar o efeito no Chromebook e conferir.

## Modo de jogo em tela cheia (A18, v0.10.24)

- Quando uma janela está em tela cheia de verdade (botão verde, ⌃⌘F, menu Janela, F11/jogos pelo `xdg_toplevel.set_fullscreen`, apps X11 pelo satellite) e é a de cima na tela dela, essa tela entra no modo de jogo. Maximizada não liga; Alt+Tab para outra janela, sair da tela cheia ou bloquear a tela desliga; com vários monitores só a tela da janela muda.
- O que o mide cede nessa tela: a cena leva só a janela em tela cheia (e diálogos por cima), sem papel de parede, ícones da mesa, janelas de baixo nem vidro, com fundo preto onde o app não cobre; os desfoques guardados da tela (barra, dock, menus) e a textura de fundo das passadas são soltos ao entrar e refeitos quando forem pedidos de novo; janelas cobertas e camadas escondidas (barra, dock, mesa) recebem o aviso de quadro no máximo uma vez por segundo.
- Barra e dock: escondidas, param relógio, bateria, rede, mídia, bandeja, apps abertos, Lixeira e configuração (a barra pergunta ao compositor a cada 200 ms em vez de 50 ms; a dock só pergunta `game_mode`) e atualizam tudo na hora ao voltar. Com a barra revelada pelo ponteiro no topo, ela volta a atualizar.
- Notificações: as não urgentes vão só para a central, sem banner e sem som (as urgentes aparecem, como no Não perturbe). O aviso de volume e brilho continua.
- Nada do sistema é desligado: rede, Wi-Fi, Bluetooth, som e o resto seguem iguais.
- Configurações → Efeitos → "Modo de jogo em tela cheia" (`[effects] game_mode`, ligado por padrão, vale na hora pelo `reload`; texto em inglês com tradução pt-BR).
- Log (`mide-logs --search "modo tela cheia"`): "modo tela cheia: ligado na tela X ("título"); scanout direto …" e "desligado na tela X", uma vez cada; "vidro: N desfoque(s) … soltos"; "barra/dock: pausada (modo tela cheia)" e "de volta". Nesta versão o scanout direto ainda não existe no DRM (a cena composta tem só a janela).
- Canal de controle: `game_mode` (`on`/`off`, tela principal) e a linha `game paused` no `launcher state`.
- Corrigidos também testes quebrados pelo formato novo dos logs (seções 28, 29 e duas checagens da 44) e a tradução de "Refresh" do Arquivos.

## Scanout direto no modo de jogo (A18, v0.10.25)

- No DRM, com a tela no modo de jogo, o buffer da janela em tela cheia vai direto ao plano principal da placa, sem a GPU compor o quadro (`src/compositor/scanout.rs` escolhe; `backend_udev::try_scanout` entrega). Condições: dmabuf com modificador, do tamanho do modo da tela, sem giro, sem recorte/escala do viewporter, superfície no canto da tela, uma superfície só com imagem, sem menus do app, diálogos, camadas à mostra (banner, menus, captura), barra revelada, aviso de volume, arrasto, prévias, encaixe, animações, capturas/gravações pendentes nem cursor desenhado pela cena; driver com DRM atômico. O buffer é testado (`test_state`) antes do `page_flip`; recusado, fica marcado e o quadro é composto como antes.
- O framebuffer da placa de cada buffer do app é criado uma vez (até 4, os jogos alternam 2 ou 3); o buffer mostrado só é solto (o app recebe o `release`) quando outro quadro aparece. O aviso de apresentação (`wp_presentation`) e os avisos de quadro seguem iguais. Voltando à composição, o primeiro quadro composto redesenha a tela inteira.
- Log (uma linha por mudança): "scanout direto: ativo na tela X" ou "scanout direto: não na tela X (motivo); quadro composto". `MIDE_NO_SCANOUT=1` desliga (diagnóstico).
- No autoteste, a lista diz o motivo (`autoteste: scanout direto não: …`), o que achou um travamento antes de chegar à sessão: ler o estado de desenho da superfície dentro do `with_surface_tree_downward` trancava de novo os dados dela.

## Feedback de scanout no linux-dmabuf (A18, v0.10.26)

- Teste do usuário com `mpv --fs` (notebook Intel, eDP-1 1920x1080): o modo de jogo ligou, mas o scanout nunca entrou ("a placa não importou o buffer: failed to add a framebuffer for the bo"): o mpv alocava os buffers no formato/modificador que o renderizador prefere (na Intel, provavelmente com compressão), que o plano principal não lê.
- Agora a janela em tela cheia no modo de jogo recebe um feedback do `linux-dmabuf` só dela (`get_surface_feedback`): primeiro uma tranche marcada como scanout (placa = nó primário `cardN`) com os formatos e modificadores do plano principal daquela tela (`IN_FORMATS`) que o renderizador também importa, depois a tranche normal. O Mesa realoca os buffers do app nesses formatos e o buffer pode ir direto à placa. Ao sair do modo (ou se outra janela vira a de tela cheia), a superfície volta ao feedback padrão. Só apps que pedem feedback por superfície recebem (o Mesa pede no EGL/Vulkan do Wayland). Nada muda com `MIDE_NO_SCANOUT=1` ou em driver sem DRM atômico. (`dmabuf::scanout_tranches`, `Dmabufs::scanout_feedback`/`set_surface_feedback`, `backend_udev::update_feedback`.)
- Antes de criar o framebuffer, o mide confere o formato e o modificador do buffer no plano principal; fora dele, o log diz qual ("o plano principal não aceita o buffer: Argb8888 modificador … (0x…) (N formato(s) no plano)"). ARGB vai como XRGB quando o plano aceita a versão opaca (a janela cobre a tela e o fundo do modo de jogo é preto: mesma imagem); senão, o formato com alfa. Erros da placa no log trazem a causa do kernel, o formato e o modificador.
- O log diz quando a tela monta o feedback ("scanout direto: tela X: feedback de scanout com N formato(s) (de M no plano principal)"). "0 superfície(s) com imagem" virou "a janela ainda sem imagem" (comum por um quadro ao entrar em tela cheia) e o caso de várias superfícies diz que são subsuperfícies.

## Prévias da dock: tema escuro e espiar a janela (v0.10.27, 2026-10-29)

- O painel das prévias (desenhado pelo compositor) tinha o fundo claro fixo; no tema escuro o título vinha em letra clara e quase sumia. Agora o painel, o contorno, a barra em miniatura e o destaque da prévia sob o ponteiro seguem o tema, com as cores dos menus do compositor (grafite no escuro; o vidro branco do destaque vira um véu leve no escuro).
- Espiar (pedido do usuário): com o ponteiro parado 400 ms numa prévia da dock, a janela dela é desenhada por cima das outras, para mostrar qual é; o foco e a ordem das janelas não mudam e, ao sair da prévia, tudo volta como estava (o clique continua escolhendo a janela). Não vale no alternador (Alt+Tab), sobre o × e para janelas minimizadas.
- Testes: duas verificações novas na seção `08-dock` (painel grafite no escuro; a janela de trás por cima depois dos 400 ms, e não antes).

## Gestos de três dedos e teclas de brilho (v0.10.28, 2026-10-29)

- Gestos do touchpad (pedido do usuário), em `src/compositor/gesture.rs`, com os eventos de deslizar do libinput:
  - três dedos para cima: o launcher entra acompanhando os dedos (aparece e encolhe até o lugar conforme eles sobem, 300 pontos para abrir inteiro); ao soltar, termina de abrir se passou de 30% do caminho, senão volta; a animação continua de onde os dedos pararam;
  - três dedos para baixo com o launcher aberto: ele sai do mesmo jeito (fecha se desceu mais de 30%);
  - três dedos para a esquerda/direita: passa entre a mesa (a janela comum de cima) e as janelas em tela cheia da tela sob o ponteiro, na ordem em que entraram em tela cheia, como os espaços do Mac; a janela chega de lado. Jogos ficam de fora (app_id `steam_app_*`, `gamescope*`, `*.exe` ou `.desktop` com a categoria `Game`) e, com um jogo em tela cheia em foco, os gestos de três dedos não fazem nada.
  - Passo `swipe dx dy` / `swipe end` no roteiro dos testes; verificações nas seções `02-launcher` e `44-tela-cheia`.
  - Limitação: sem janela comum na tela, deslizar para a "mesa" não faz nada (ainda não há espaços de verdade).
- Teclas de brilho (bug do usuário no Acer e no Chromebook): a tecla chegava, mas o `brightnessctl` 0.5 recebia `-n 1%` com espaço; o valor do `-n` é opcional e precisa vir colado, então o `1%` virava a operação e o programa só mostrava o aparelho, sem mudar o brilho (e saía com 0). Agora `--min-value=1%`, com teste de unidade.
- Bloqueio por tempo sem uso (bug do usuário: a tela bloqueava e apagava com "Nunca" escolhido): Configurações → Bloqueio de tela gravava `[lock]` no arquivo, mas não pedia ao compositor para reler (`reload`), e a escolha só valia no próximo login; o compositor seguia com o padrão (bloquear em 5 min, apagar em 10). Agora as três opções do bloqueio pedem o `reload` na hora.

## Tudo nítido em escala fracionária, lâmpada e bateria do Chromebook (v0.10.29, 2026-10-29)

- Pedido do usuário (Chromebook 2K em 150% e o Acer em 150%): a barra, a dock, os ícones, os títulos das janelas e o relógio da tela de bloqueio saíam borrados (desenhados em escala 1 e esticados pelo compositor), e no Chromebook os títulos pareciam espaçados.
- `mide::shell::scale` (novo): `SurfaceScale` com `wp_fractional_scale` + `wp_viewporter` para os clientes de camada que desenham por conta própria; o app desenha a imagem em pixels (pontos × escala, com `draw::set_scale`) e o viewport dá o tamanho em pontos.
- Barra, dock, launcher e notificações passaram a desenhar na resolução real (texto, ícones carregados no tamanho em pixels, menus, dicas, painéis, listas de Downloads/Lixeira, banners); entrada, vidro e posições mandadas ao compositor continuam em pontos. Em escala 1, o desenho é o mesmo de antes.
- Compositor: títulos das janelas e dicas dos botões desenhados em pixels da tela (antes em escala 1 e esticados; a origem do elemento precisa ser a imagem inteira em pixels, senão o Smithay recorta só o começo dela).
- Lâmpada mágica e foto de fechar: a foto da janela é tirada na resolução da tela, e o tamanho e o raio dos cantos vão ao shader na mesma medida (antes o raio ia em pixels e o tamanho em pontos: em 150% os cantos cresciam na animação; a barra e o título também saíam maiores e fora do lugar na foto).
- mide-ui: a tela de bloqueio desenha na escala da tela principal (as outras telas continuam em escala 1).
- Ficam de fora: o Terminal e a Captura ainda usam `fixed_scale` (pintam a grade e a imagem em pixels por conta própria).
- Bateria (pedido do usuário, Chromebook com MrChromebox e bateria paralela, que o firmware dá como ausente): `mide::battery` lê pelo kernel; sem bateria presente lá, usa o `/run/cros-ec-battery.json` do serviço `cros-ec-battery` (repositório chromebook-linux-fixes do usuário) quando recente, e por último o EC direto (`/dev/cros_ec`, ioctl `CROS_EC_DEV_IOCRDMEM`, memória da bateria em 0x40) quando o usuário pode lê-lo. Baterias de aparelhos (`scope=Device`) e `present=0` não contam. A barra usa esse caminho.

## Terminal nítido, bateria detalhada, ponteiro, barra de título, Alt+Tab e brilho (v0.10.30, 2026-10-29)

- Terminal nítido em 125/150/200% (pedido do usuário no Chromebook 2K: texto e título embaçados e espaçados): sem `fixed_scale`; a grade é desenhada em pixels inteiros (célula medida na fonte do tamanho real e dividida pela escala, para colunas e cliques baterem), com quadros, cursor, sublinhados e imagens; em escala 1, igual.
- Menu da bateria como no Mac: carga e estado (carregando, na bateria, carregada, na tomada sem carregar), tempo restante ou até carregar (potência suavizada em ~1 min, sem tempo abaixo de 0,5 W), consumo/carga em W, saúde (cheia/projeto) e ciclos, pelos três caminhos (kernel em energia ou carga, arquivo do serviço do Chromebook e EC).
- Configurações → Mouse e trackpad → Tamanho do ponteiro (16 a 96 pontos, `[input] cursor_size`), na hora no compositor (o cursor agitado cresce a partir dele) e `XCURSOR_SIZE` para os apps abertos depois.
- Barra de título: o fundo é um degradê vertical contínuo (shader `GRADIENT_RECT_SRC`), no lugar da metade de cima mais clara com degrau.
- Alt+Tab: a janela escolhida na cor de destaque do sistema (contorno cheio e fundo translúcido), seguindo Configurações → Aparência.
- Teclas e controle de brilho: pelo logind (`Session.SetBrightness`, permitido ao usuário da sessão ativa, sem regra do udev nem grupo `video`), depois escrevendo no arquivo e só então o `brightnessctl`; a luz de fundo escolhida é a do firmware antes da de plataforma e da "raw" (como o GNOME). No Chromebook, as teclas de brilho não funcionavam mesmo com o `brightnessctl` corrigido.
- Não reproduzido no teste (VS Code espaçado e tela de bloqueio borrada no Chromebook, em 2560x1600 a 150%): no compositor de teste, nesse tamanho, os dois saem nítidos; falta o diagnóstico na máquina.

## Fonte própria da interface (v0.10.31, 2026-10-29)

- Bug do usuário no Chromebook: relógio da tela de bloqueio, título do Terminal ("bash — 86×26") e outros textos com letras espaçadas e outro desenho, enquanto no Acer saíam certos. Causa: o cosmic-text pede a "Open Sans" para `Family::SansSerif` e, sem ela, cai na reserva dele; no Acer a reserva era a Noto Sans, no Chromebook outra fonte.
- O mide traz a fonte da interface: `data/fonts` com a Noto Sans (normal, semi-negrito, negrito) e a Noto Sans Mono (normal, negrito), licença OFL (`data/fonts/OFL.txt`), instaladas pelo `mide-update` em `~/.local/share/mide/fonts`.
- mide-ui: `ui::text::font_system()` carrega as fontes do mide (`<pasta de dados>/mide/fonts`) e escolhe a família do texto: a Noto Sans do mide, senão a "sans-serif" do fontconfig (a dos outros apps); o compositor (títulos e dicas) usa a mesma. A de largura fixa continua pelo fontconfig.

## Tamanho do ponteiro também no plano da placa (v0.10.32, 2026-10-29)

- Bug do usuário: mudar "Tamanho do ponteiro" não aumentava a seta na sessão de verdade. O cursor vai ao plano de cursor da placa (DRM), e o compositor só mandava imagem nova quando o nome mudava ("default" continuava "default"); o teste do agente usava o cursor desenhado na cena, que mudava.
- Agora a imagem do plano é feita no tamanho em pixels da tela (pontos × escala da tela × crescimento do agito; antes ia em pontos e saía menor em 150%) e o nome mandado à placa leva o tamanho (`default@36`).

## Tela de login do mide (C5, 2026-10-29)

- `mide-login` (src/bin/mide-login/): greeter do `greetd` com o visual da tela de bloqueio (relógio, data, fotos dos usuários, campo em vidro sobre o papel de parede desfocado pelo compositor). Como no GDM: lista de usuários (AccountsService no D-Bus, com nome completo e foto; sem ele, o `/etc/passwd` entre `UID_MIN` e `UID_MAX` do `login.defs`) e "Outro…" (digitar o nome); a pergunta do PAM que o greetd repassar (senha escondida; código de verificação e outras perguntas visíveis; avisos e erros na tela); senha errada com o aviso e o campo balançando; com um usuário só, já começa nele; setas e Enter na lista, Esc volta; sessão escolhida na lista de baixo (Wayland e X11 pelo `startx`, a do mide primeiro; a última de cada usuário fica lembrada em `$XDG_STATE_HOME/mide-login/state`, e a escolhida na hora vence a lembrada); layout de teclado (os do `/etc/default/keyboard`, trocados pelo `layout N` do compositor) quando há mais de um; Repouso, Reiniciar e Desligar pelo logind (também elogind); nítido em escala fracionária.
- Protocolo IPC do greetd escrito aqui (`greetd.rs`: tamanho em u32 + JSON; `create_session`, `post_auth_message_response`, `start_session` com comando e ambiente da sessão, `cancel_session`). A senha nunca é guardada nem vai ao log; quem confere é o greetd pelo PAM.
- Compositor em modo de login (`mide --login` ou `MIDE_LOGIN=1`, `src/compositor/login.rs`): sem barra, dock, mesa, notificações, portais, agente do polkit, XWayland nem apps de início; a tela de login usa o protocolo de bloqueio (fundo desfocado, todas as telas cobertas, nenhum atalho abre nada, a tela apaga sem uso, greeter que cai é reaberto); quando o greeter "desbloqueia" (sessão aceita pelo greetd), o compositor sai e o greetd inicia a sessão.
- `data/mide-login-install` (e `--uninstall`): instala o greetd, copia os programas, a fonte e a configuração de telas/teclado/papel de parede para fora da pasta pessoal, escreve o `/etc/greetd/config.toml` (com cópia de segurança) e troca o gerenciador de login (hoje o LightDM nesta máquina), com volta fácil. Documentado no `INSTALATION.md`. Não foi rodado aqui (precisa de sudo e muda o boot).
- Testes: `tests/fake/greetd` (greetd falso: senha "segredo", "dois" com código, recusa) e a seção `45-login` (12 verificações: senha certa com a sessão do mide e o compositor saindo, senha fora do log, memória da escolha, senha errada pedida de novo, segundo fator, trocar de usuário, escolher a sessão, outro usuário pelo nome, desligar, relógio nítido em 1,5); testes de unidade do protocolo, do `/etc/passwd`, das sessões e da memória.
- Falta: conferir com o greetd de verdade numa máquina (instalar, entrar, sair, desligar pela tela), acessibilidade além do teclado (leitor de tela, alto contraste), lista de usuários grande (rolagem) e o tema escuro (hoje sempre claro sobre o papel de parede, como o bloqueio).

## Visão de todas as janelas com quatro dedos (2026-10-29)

- Pedido do usuário: a visão em mosaico de todas as janelas (como o Mission Control do Mac), com gestos de quatro dedos no mesmo espírito dos de três.
- `src/compositor/overview.rs`: quatro dedos para cima levam as janelas comuns da tela sob o ponteiro (sem pai, fora da tela cheia) a um mosaico acompanhando os dedos (cada janela interpola posição e zoom entre o lugar dela e o do mosaico, pelo mesmo caminho de desenho da animação de maximizar: nada é fotografado); soltando depois de 30%, completa; antes, volta; para baixo fecha do mesmo jeito. Mosaico: o número de colunas que deixa as janelas maiores, na área livre (sem barra e dock), linhas centradas, ordem pela posição real; título em cápsula embaixo de cada uma, fundo escurecido; refeito sozinho se uma janela abre ou fecha com a visão aberta.
- Na visão: o ponteiro destaca a janela com um contorno na cor de destaque; clique traz ela para a frente com foco e fecha; Esc ou clique no vazio fecham sem mudar o foco; barra e dock continuam por cima e clicáveis. Atalho `overview` (Super+W), editável em Configurações → Teclado ("Mostrar todas as janelas").
- Quatro dedos para os lados: a próxima/anterior janela comum da tela vem para a frente (ordem de empilhamento), com uma transição curta. Jogo em tela cheia em foco: gestos de quatro dedos ignorados, como os de três.
- Testes: passo `swipe4 dx dy`/`swipe4 end` no roteiro; seção `46-visao-janelas` (abrir, voltar com pouco caminho, clicar, Esc, fechar para baixo, lados, Super+W, quadro no meio do gesto, escala 1,5 com o destaque, jogo ignorado).
- Fica de fora: desfoque do fundo (só escurecido), janelas minimizadas na visão e a tecla Mission Control/F3 dedicada (o atalho pode ser gravado nela pelas Configurações).

## Teclado na tela (`mide-keyboard`, 2026-10-30)

- Feito do zero no mide (pedido do usuário, Chromebook conversível). O compositor oferece o `zwp_text_input_v3` (apps avisam o campo de texto com foco: GTK, Qt, Chrome, Firefox) e o `zwp_input_method_v2` (`src/compositor/input_method.rs`); o `mide-keyboard` é o método de entrada da sessão, iniciado com o shell (sem janela até um campo pedir).
- Aparece quando um campo ganha o foco, sozinho no modo tablet (pergunta `tablet_mode` ao compositor, que o agente do modo tablet expõe) ou sempre com Configurações → Teclado → "Mostrar o teclado na tela ao digitar" (`[keyboard] on_screen`); some quando o campo perde o foco ou pela tecla de esconder (até o próximo campo).
- Camada na borda de baixo, acima da dock, reservando a altura (as janelas maximizadas sobem); vidro, tema claro/escuro, cor de destaque, nítido em escala fracionária (`mide::shell::scale`). Letras (ç no layout br), números e símbolos, Shift (duas vezes = maiúsculas fixas), apagar com repetição, espaço, Enter; segurar uma letra mostra as variações (á à â ã ä, é ê, ç, ñ...), como no iPad. Funciona com o mouse e com o toque.
- O texto vai pronto ao app (`commit_string`, acentos sem depender do layout); apagar usa `delete_surrounding_text` quando o app informa o texto em volta, senão a tecla; Enter, setas, Tab e Esc entram como teclas de verdade pelo canal de controle (`osk key NOME`).
- Testes: seção `49-teclado-tela` (abre com a opção, fica acima da dock, "olá" com o á pela variação e um apagar chega ao zenity, esconder, sem modo tablet não abre, escala 1,5 nítida).
- Falta: conferir no Chromebook (toque de verdade e o modo tablet ligando o teclado sozinho), popups de candidatos de métodos de entrada de terceiros (não desenhados), emoji.

## Luz do teclado (2026-10-30)

- Pedido do usuário: como no GNOME, Ctrl + teclas de brilho da tela ajustam a luz do teclado (sem o Ctrl, continua o brilho da tela); as teclas próprias (`XF86KbdBrightnessUp/Down`, `XF86KbdLightOnOff`) também, inclusive com a tela bloqueada.
- `mide::system`: a luz é a primeira `*::kbd_backlight` de `/sys/class/leds` (a `chromeos::kbd_backlight` do Chromebook antes das outras), ajustada pelo logind (`Session.SetBrightness("leds", ...)`, sem regra do udev) ou escrevendo no arquivo; passos de 10% (um nível por aperto quando há poucos, como 0 a 3), podendo desligar; a tecla de liga/desliga volta ao nível de antes. `MIDE_LEDS_DIR` aponta uma pasta falsa nos testes (no modo de teste, sem ela, não há luz de teclado).
- Aviso flutuante do compositor com um ícone próprio de teclado com luz e a barra de nível; a central de controle da barra ganha o deslizante "Luz do teclado" só quando a luz existe, acompanhando as teclas na hora (linha `keyboard_light <aperto> <nível>` na resposta do `launcher state`).
- Testes: unidade (passos e escolha da luz) e cinco verificações na seção 29 (Ctrl + brilho muda a luz e não a tela, aviso com a barra, teclas próprias com desligar e voltar, a barra recebe o nível, sem luz nada muda).

## Tela de toque, modo tablet e rotação automática (2026-10-30)

- Pedido do usuário (Chromebook conversível, que no GNOME faz tudo isso). `src/compositor/touch.rs` e `rotation.rs`.
- Tela de toque (libinput `Touch*` no DRM): o toque num app vai como `wl_touch` (o seat ganhou o toque; a janela tocada vem para frente com o foco). Nas partes do mide (barra de título, luzes, bordas, barra, dock, mesa, launcher, tela de bloqueio, visão das janelas) e nos apps do mide (app_id `mide*`, o mide-ui ainda não trata toque), o toque vira ponteiro: tocar e soltar = clique (dois toques = duplo clique, maximiza pela barra), arrastar = arrasto (move a janela pela barra), segurar parado 600 ms = botão direito. A posição vem como fração do painel e é mapeada na tela interna (eDP/LVDS/DSI) já girada.
- Modo tablet pela chave do kernel (`SW_TABLET_MODE`): log "modo tablet: ligado/desligado"; o teclado e o touchpad internos param (`config_send_events_set_mode(DISABLED)` do libinput; internos = fora de USB/Bluetooth pelo caminho no `/sys`; nunca a chave nem a tela de toque) e voltam ao sair. O canal de controle responde `tablet_mode` (`on`/`off`, usado pelo `mide-keyboard`) e `orientation_sensor` (`yes`/`no`).
- Rotação automática pelo `iio-sensor-proxy` (`net.hadess.SensorProxy`, `ClaimAccelerometer`, `AccelerometerOrientation` e o sinal `PropertiesChanged`, numa thread): como no GNOME, com a chave de modo tablet a tela só gira no modo tablet (no modo notebook fica normal); sem a chave, gira sempre. Mapeamento do mutter: left-up = 90, right-up = 270, bottom-up = 180. A saída ganha a transformação do Wayland; camadas, janelas e o arranjo das telas se refazem; a cena é desenhada numa textura no tamanho da tela girada (os shaders do mide usam a posição do pixel) e a textura vai girada para o quadro de verdade; sem cursor no plano da placa nem scanout direto enquanto girada; véu preto esmaecendo (260 ms) na troca, com o interruptor de animações.
- Trava de rotação: `[display] rotation_lock`, botão "Trava de rotação" na central de controle (só com sensor) e em Configurações → Monitores (também só com sensor), valendo na hora (`reload`).
- Testes: passos `touch down/move/up`, `tablet on|off` e `orientation ...` no roteiro; `mide-janela-teste toque` (app que trata `wl_touch`); seção `48-toque-tablet` (toque no app, arrastar e dois toques na barra, segurar na mesa abre o menu, modo tablet, o teclado na tela abrindo sozinho no modo tablet, giro sem/com a chave, modo notebook, trava, escala 1,5, quadro girado conferido).
- Só no aparelho: o toque de verdade pelo libinput, a chave de modo tablet, o sensor do `iio-sensor-proxy`, o teclado/touchpad internos parando, e a imagem girada no DRM (o caminho é o mesmo do backend de teste, mas a orientação física só se confere na tela). Ficam de fora: o estado inicial da chave ao iniciar já dobrado (o libinput só avisa mudanças), gravação de tela e captura com a tela girada (os tamanhos usam o modo sem giro), o cursor no plano da placa e o scanout direto com a tela girada.

## v0.10.35: Usuários e grupos e opções da tela de início de sessão (2026-10-30)

- `mide::accounts` (`src/platform/accounts.rs`): cliente do AccountsService no barramento do sistema (zbus bloqueante, numa thread): lista os usuários comuns (nome, foto, administrador/padrão, dica de senha, entrada automática, o atual primeiro), muda nome, foto (recortada no meio, 256x256 PNG no cache do usuário), dica e tipo de conta, cria e apaga usuários (com ou sem a pasta pessoal) e define a senha do usuário novo com o hash `$6$` (crate `sha-crypt` 0.5 do RustCrypto, sem recursos extras; sal do `/dev/urandom`) ou deixa a pessoa escolher no primeiro login (`SetPasswordMode(1)`). As chamadas que mudam algo vão com `ALLOW_INTERACTIVE_AUTHORIZATION`: o polkit pede a senha de administrador pelo `mide-polkit-agent`. `MIDE_ACCOUNTS_TEST` (só em desenvolvimento) dá contas de teste na memória.
- Configurações → **Usuários e grupos** (`mide-settings users`), abaixo de Bloqueio de tela: lista em cartão com foto redonda ou iniciais, nome e tipo de conta; clicar abre a folha do usuário (mudar imagem pelo seletor de arquivos, nome completo, dica, tipo de conta e "Apagar usuário…" com a opção de apagar a pasta pessoal, nos outros usuários); "Adicionar usuário…" com tipo de conta, nome completo, nome da conta sugerido (sem acentos, minúsculo), senha e confirmação ou "escolhe a senha ao entrar pela primeira vez". Sem AccountsService, aviso para instalar o pacote.
- **Tela de início de sessão** (mesma seção, gravando em `[login]`): iniciar sessão automaticamente como (`autologin`), mostrar como lista ou nome e senha (`show`), botões Repousar/Reiniciar/Desligar (`power_buttons`), dicas de senha (`password_hints`), menu de entrada (`input_menu`) e mensagem (`message`). Com a tela de login do mide instalada, "Aplicar à tela de início de sessão…" roda `pkexec /usr/local/lib/mide-login/mide-login-install --sync USUARIO`; sem ela, a nota de como instalar.
- `data/mide-login-install`: o próprio instalador vai para `/usr/local/lib/mide-login/` (o pkexec roda uma cópia só do root) e ganhou `--sync USUARIO` (pelo pkexec, só o próprio usuário): copia de novo a configuração e o papel de parede (agora lidos com as permissões do usuário, `runuser`, e o papel de parede só PNG/JPEG/WebP) e escreve ou tira o `[initial_session]` do `/etc/greetd/config.toml` conforme `[login] autologin`, com o `Exec` da sessão do mide instalada.
- Testes: unidades de `accounts` (sugestão e validação do nome da conta, vetor do SHA-crypt, sal, contas de teste, foto 256x256); três verificações novas na seção 11 da bateria (adicionar usuário com senha, opções em `[login]`, Aplicar chama o `--sync`); quadros conferidos em 1366x768 e em escala 1,5. O `--sync` foi conferido com `bash -n` e as funções de TOML (ler `[login] autologin`, tirar o `[initial_session]`) num arquivo de teste; não rodou como root aqui.

## v0.10.35: telas de login e de bloqueio no estilo do macOS Sonoma/Tahoe (2026-10-30)

- Pedido do usuário depois de testar a tela de login (C5): "há falhas de ui que não estão acompanhando a mesma qualidade", com fotos da janela de início de sessão do Mac e documentos sobre as opções dela.
- `mide::lockscreen` (`src/shell/lockscreen.rs`), comum às duas telas: data pequena em cima da hora grande, foto redonda recortada no meio (sem foto, as iniciais num círculo cinza em degradê; "Outro…" com a silhueta), texto branco com sombra leve, botões redondos de vidro com o nome embaixo, Wi-Fi e bateria desenhados no canto de cima à direita (lidos numa thread a cada 15 s), menu claro com ✓ e destaque na cor de destaque, e as opções `[login]` (`LoginOptions`) e os dados do AccountsService (nome, foto, dica de senha).
- mide-ui: `ui.lock_field` (campo de vidro com texto branco, aviso de Caps Lock, botão → quando há algo digitado, roda girando enquanto confere; só o campo com foco recebe o teclado, para nome e senha juntos), `Input::caps_lock` e símbolos embutidos de desligar, reiniciar, repousar, seguir, voltar, Caps Lock e pessoa.
- `mide-login`: fotos dos usuários na metade de baixo; ao escolher, foto grande, nome e o campo; Cancelar (botão redondo) volta à lista; Desligar/Reiniciar/Repousar só na lista (ou com um usuário só), como no Mac; sessão e layout do teclado como itens do canto de cima que abrem um menu; modo "nome e senha" (`[login] show = "name"`, e "Outro…" na lista) com os dois campos (Tab troca; a senha vai na primeira pergunta secreta do PAM); senha errada só balança o campo; a dica de senha aparece depois de três tentativas (`password_hints`); a mensagem (`message`) acima dos botões; `power_buttons` e `input_menu` respeitados.
- `mide-lock`: o mesmo visual (relógio, foto do AccountsService, campo de vidro com Caps Lock e →, a roda conferindo, Wi-Fi e bateria, a dica depois de três erros e a mensagem de `[login] message`).
- Testes: seção `45-login` com as coordenadas novas e três cenários novos (dica depois de três tentativas, Cancelar volta à lista, modo nome e senha), 15 ok; a nitidez da hora em escala 1,5 medida de novo (28% de branco puro em 1x, 32% em 1,5); seção `18-bloqueio` 15 ok; unidades de `lockscreen` (opções e iniciais).
- Fica para depois: troca rápida de usuário (o Mac permite entrar com outro usuário sem sair do primeiro; com o greetd seria preciso outro terminal virtual), usuário convidado e o Touch ID (leitor de digital pelo PAM do sistema, quando houver).

## v0.10.35: menus do app que não cabem na barra (2026-10-30)

- Pedido do usuário (foto com o VS Code numa tela pequena: "Arquivo", "Editar"... passando por cima dos ícones da direita). A barra desenha primeiro os itens da direita e dá ao nome do app e aos menus dele só o espaço até lá (com 16 pontos de folga). Os menus que não cabem saem da barra, do fim para o começo, e entram no menu com o nome do app, depois de um separador abaixo de Ocultar/Encerrar, cada um com a setinha ›; passar o ponteiro (ou clicar) abre ao lado o submenu igual ao da barra (mesmos itens, atalhos, marcas e submenus; GTK com `submenu-action`), à direita do menu ou à esquerda se não couber. Só os que não cabem saem, com histerese (`menus_that_fit`: diminui na hora quando falta espaço e só volta com 32 pontos de sobra), para o relógio mudando de largura não fazer um menu ir e voltar. Se nem o nome cabe, ele encolhe com reticências. No macOS, o que não cabe é simplesmente cortado; aqui fica acessível. Log "barra: menus do app sem espaço: N de M no menu do nome (...)" e "submenu aberto: ...".
- Testes: unitários de `menus_that_fit` e `ellipsize`; `mide-menu-teste` com `MENU_TESTE_MUITOS=1` (13 menus, como uma IDE); seção `23-menu-global` com 1024x768 (7 de 13 no menu do nome, submenu ao passar, clique chega ao app, quadro com o submenu), 1920x1080 em escala 1,5 (5 de 13) e 1366x768 com poucos menus (nada sai da barra). Conferido também a 1366x768 com os 13 menus (4 saem). Falta o usuário conferir com o VS Code de verdade na tela pequena.

## Modo tablet como no iPad: giro animado, toque girado, launcher pelo dedo, gestos e teclado do iPad (2026-10-30)

Pedido do usuário depois de testar a v0.10.34 no Chromebook (2256x1504, escala 1,5).

- **Giro animado** (`rotation.rs`, `render.rs`): o giro pedido (`rotation::set`) só vale no próximo quadro da tela, que antes tira a foto da cena como está (`render_inner` numa textura à parte). Durante `mide::motion::SCREEN_ROTATE` (480 ms, curva `ease_in_out`), o shader `spin` desenha a foto girando do ângulo antigo para o novo e a cena nova entrando do ângulo antigo, as duas cabendo na tela (`fit_zoom`), uma esmaecendo e a outra aparecendo, sobre preto, como no iPad. Sem as animações, gira na hora; sem quadro em 300 ms (tela apagada), gira sem animação. `MIDE_ROTATE_MS` deixa o giro lento (testes).
- **A interface se refaz para a tela girada** (`rotation::commit`): camadas rearranjadas, janelas maximizadas e encaixadas no lugar equivalente da área nova (pela fração, como na volta de monitor), em tela cheia no tamanho novo, soltas trazidas para dentro (encolhem só o que passa) e no modo tablet maximizadas; a escala de cada superfície é mandada de novo. No DRM, refazer as telas (udev, volta da sessão, Configurações) zerava a rotação (`set_output_mode` com `Transform::Normal`): agora a rotação continua (o mesmo no backend de teste).
- **Nitidez girada**: a cópia da textura intermediária para o painel deixou de passar pelo tamanho lógico arredondado (1504/1,5 = 1002,67 → 1003, esticando a imagem meio pixel e borrando tudo); é um pixel da textura para um da tela, pela transformação da saída. Conferido: girada 180° em 2256x1504 a 1,5, a barra e a janela saem idênticas, pixel a pixel, à tela normal.
- **Toque com a tela girada**: o mapeamento painel → tela girada está certo (conferido com o passo novo `touch panel down X Y`, em pixels do painel, em `left-up` e `right-up`). Sentido do giro igual ao do mutter (`left-up` = `_90`, o topo da cena na borda direita do painel no Smithay). Aparelho deitado (`undefined`): fica a última orientação; ao entrar no modo tablet a orientação é lida na hora (`rotation::read_now`), sem esperar mudança.
- **Launcher pelo dedo e pelo mouse** (`mide-launcher`): recebe o toque de verdade (`wl_touch`; camadas `mide-launcher` e `mide-keyboard` em `input::TOUCH_LAYERS`). Arrastar o dedo em qualquer lugar passa a página, que acompanha o dedo e termina de passar (30% ou rápido) ou volta; com o mouse, o mesmo arrastando no vazio. Modo de edição como no iPad/Launchpad: segurar um ícone (`mide::motion::EDIT_HOLD`, dedo ou botão) ou arrastar um ícone com o mouse; os ícones balançam (±2,2°, `ICON_JIGGLE`, cada um num tempo), dá para arrastar, reordenar e juntar em pastas; o "OK" no canto, toque no vazio ou Esc saem; AppImages instalados ganham o selo "−" (remover).
- **Gestos das bordas no modo tablet** (`touch.rs`, `[tablet] edge_gestures`): de baixo para cima, o launcher sobe acompanhando o dedo (o gesto de três dedos reaproveitado); subindo e parando, a visão das janelas; do canto de cima à direita para baixo, a central de controle; do canto de cima à esquerda, as notificações (painel do relógio). Toque parado na borda continua toque comum. A barra recebe os pedidos na linha `request ...` do `launcher state` (a cada 50 ms).
- **Apps em tela inteira no modo tablet** (`[tablet] maximize_windows`): janela nova abre maximizada; ao entrar no modo tablet, as abertas maximizam. **Alvos maiores** (`[tablet] large_targets`): dock com ícones de 58 pt (`tablet_large` no canal de controle) e itens da barra superior acertados pelo mais perto (até 22 pt). Os três em Configurações → Monitores → Modo tablet.
- **Teclado na tela aparecendo nos apps do mide**: o mide-ui passou a falar `zwp_text_input_v3` (campo de texto, área de texto, campo das telas de bloqueio/login e `Ui::wants_text_input` para editores próprios, usado no Writer); o texto do teclado entra como texto digitado. Na sessão, `GTK_IM_MODULE=ibus` (do im-config) vira `wayland` e `QT_IM_MODULE=ibus` sai (`data/mide-session`): com o IBus no meio os apps GTK nunca avisavam o compositor. Chrome/Electron precisam de `--enable-wayland-ime --wayland-text-input-version=3` (ou `chrome://flags`, "Wayland text-input-v3"); Firefox no Wayland já usa.
- **Teclado do iPad** (`mide-keyboard`): barra de atalhos (desfazer, refazer, recortar, copiar, colar; símbolos novos no mide-ui), teclado flutuante (botão na barra ou juntar dois dedos; 400 pt, arrastável pela alça, lugar guardado; soltar na borda de baixo, abrir os dedos ou o botão voltam a acoplar), espaço segurado (ou arrastado) vira trackpad que anda com o cursor, puxar a letra de cima para baixo digita o número (mostrado pequeno na tecla), dois espaços viram ". " (`[keyboard] osk_period`), som das teclas (`[keyboard] osk_sound`, som `keyboard-click` no tema do mide), símbolos nítidos nas teclas especiais e subida deslizando (`KEYBOARD_SLIDE`). Som das teclas e o atalho "." em Configurações → Monitores → Modo tablet (em Teclado, desciam a lista de atalhos que a bateria clica).
- Testes: seção 48 (+ toque girado nos dois sentidos, janela maximizada na tela girada, aparelho deitado, giro animado, nitidez 1,5 girada pixel a pixel), seção 49 (+ número puxando a letra, trackpad, barra de atalhos, flutuante, dois espaços) e seção nova `50-tablet-gestos` (gestos das bordas, apps em tela inteira, dock maior, launcher pelo dedo e pelo mouse, modo de edição).

## v0.10.36: launcher com 1 s para editar, dock mais suave e atalhos de apps (2026-10-30)

- Pedidos do usuário depois de testar a v0.10.35.
- Launcher: o modo de edição só começa segurando o ícone parado por 1 s (`mide::motion::EDIT_HOLD`, com o dedo ou com o botão); fora dele os ícones não se arrastam e arrastar passa a página (com o mouse também), o que acaba com os toques que escorregavam e tiravam ícones do lugar no modo tablet.
- Dock com ocultar automaticamente: desliza em 420 ms (antes 200), pela curva mais macia (começa e termina devagar) e pelo tempo de verdade entre os passos (sem engasgar sob carga); o vidro é desenhado inteiro no lugar da dock também quando ela está parte fora da tela (antes era recortado na borda e virava uma pílula crescendo de baixo, sem acompanhar os ícones). A barra e a dock na tela cheia usam a mesma duração.
- Clique direito num app do launcher: "Adicionar à dock" (fixa no fim dos fixados; a dock percebe a mudança do `dock.toml` sozinha) e "Adicionar à área de trabalho" (cópia executável do `.desktop`, que a mesa abre com o nome e o ícone do app, sem perguntar); nos AppImages do mide, "Mover para a Lixeira" depois de uma linha. Módulo `mide::shell::shortcuts` (fixados da dock, achar o `.desktop` de um app, criar o atalho), usado pelo launcher e pela dock.
- Testes: seções launcher (22 ok, com o menu novo), gestos do tablet (10 ok, com "arrastar sem segurar passa a página"), toque e tablet, dock (as três) e Configurações: 135 ok; unidade do atalho na pasta.
- Fica para depois: remover o app pelo launcher para qualquer app (depende da instalação de programas pela interface, E6/E7).

## v0.10.37: dock que se esconde com a ampliação e as prévias (2026-10-30)

- Com a ampliação ligada, os ícones (desenhados noutra camada, `mide-dock-zoom`) apareciam de uma vez no lugar final enquanto a dock ainda subia: a camada da ampliação e a do ícone pulando passam a deslizar junto com a dock (a mesma margem de baixo a cada passo).
- A dock não se recolhe enquanto está em uso: ponteiro nela, menu aberto, botão apertado, ícone ampliado ou as prévias das janelas à mostra (o ponteiro nas prévias sai da dock). Na hora de esconder, se ainda estiver em uso, confere de novo depois. O compositor responde `preview state` (`open`/`closed`) no canal de controle.
- Testes: seções da dock 50 ok, com o caso novo (ponteiro nas prévias com a janela maximizada por cima: a dock fica; sem ele, ela se esconde, conferido à mão).

## v0.10.38: atalhos prontos para executar, mesa nos monitores externos e "+" menor (2026-10-30)

- Pedidos do usuário depois de testar a v0.10.37 (dock e modo de edição do launcher aprovados).
- "Adicionar à área de trabalho" (launcher): o atalho já sai com leitura e escrita para todos e executável (`rwxrwxrwx`) e confiado no registro dos programas confiáveis (`programs::trust`), então a mesa mostra o nome e o ícone do app e abre sem perguntar. Antes a cópia ficava só executável, sem a confiança, e a mesa mostrava o nome do arquivo. Um atalho que já existia é acertado de novo ao adicionar.
- Área de trabalho nos monitores externos: a mesa principal abre uma mesa (`mide-desktop --output NOME`) em cada monitor ligado que não é o principal, e fecha quando ele sai (pergunta `outputs` ao compositor a cada 1,5 s; as extras morrem junto com a principal pelo sinal do pai). Espelhando, nenhuma. A mesa extra não tem ícones (como no macOS, ficam só na principal), mas tem o mesmo menu do fundo (Nova pasta, Novo arquivo, Colar, Abrir no Terminal, Mostrar no Arquivos, Mudar papel de parede…, sem o Organizar); o que ela cria vai para a pasta da área de trabalho e aparece na principal, no próximo lugar livre; clique no vazio mostra a mesa. O compositor põe uma camada sem tela cujo nome termina em `@NOME` naquela tela.
- Configurações → Papel de parede: o "+" de "Adicionar imagem…" com 1/3 do tamanho, pelo `Tile::Symbol` novo do mide-ui (símbolo embutido do kit, na cor do texto secundário, nítido em qualquer escala).
- Testes: seção da área de trabalho 16 ok (dois casos novos: a camada no monitor externo e a Nova pasta pelo menu dele); unidade do atalho (permissões, confiança e o atalho antigo acertado); conferido na imagem o menu na segunda tela e o "+" novo.

## v0.10.39: submenus sem atraso nem dois destaques (2026-10-30)

- Pedido do usuário: ao sair de um item com submenu (Novo arquivo) para outro (Nova pasta), as duas linhas ficavam destacadas e o submenu demorava a fechar (300 ms fixos), dando a impressão de lentidão.
- No mide-ui, os submenus passam a usar o "triângulo seguro" do macOS, medido pelo movimento: fora da linha do submenu, cada passo do ponteiro (de 4 pontos ou mais) tem de cair no triângulo entre a posição anterior e a borda de perto do submenu. Indo até ele, o submenu continua aberto e a linha dele é a única destacada; em qualquer outro movimento, o destaque passa na hora para a linha sob o ponteiro e o submenu fecha (ou o outro submenu abre); parado no caminho por 300 ms, fecha. Vale para todos os menus do mide-ui (mesa, Arquivos, apps).
- Testes: unidade `triangulo_seguro_do_submenu` (diagonal para o submenu à direita e à esquerda, subir e descer reto, voltar); conferido em captura no menu da mesa: subir de Novo arquivo para Nova pasta deixa só ela destacada, sem submenu; descer reto passa para Colar na hora; a diagonal atravessa Colar até o submenu sem fechá-lo. Seções barra, área de trabalho, Arquivos e menu Janela: 81 ok.

## v0.10.40: modo tablet como o iPadOS, foco dos campos e dock sem resto na tela (2026-11-01)

- Pedido do usuário: no modo tablet, o mide se comporta como o iPadOS sem ele precisar apontar cada detalhe. A referência fica em `docs/tablet-ipados.md` (comportamento do iPadOS com as fontes, o que o mide faz e a ordem do que falta).
- Visão das janelas (mosaico): × no canto de cima à direita de cada janela fecha; arrastar o cartão 90 pontos para cima fecha (como o seletor de apps do iPad); tocar escolhe a janela (agora ao soltar); a última janela fechada tira a visão.
- Gestos de três e quatro dedos direto na tela (os mesmos do touchpad): três para cima abrem o launcher, para baixo fecham; quatro para cima abrem a visão das janelas. Os toques que já estavam na tela são cancelados nos apps.
- Borda de baixo no modo tablet: deslizar curto (menos de 90 pontos) mostra a dock por cima do app por 4 s; mais longo, o launcher; subir e parar, a visão das janelas.
- Dock: no modo tablet, sem ampliação dos ícones; com o teclado na tela aberto, escondida (consulta `osk_open` ao compositor); escondida, desce 5 pontos abaixo da borda (sem o fio de vidro que sobrava) e uma faixa invisível de 2 pontos na borda (`mide-dock-peek`, com buffer transparente) traz a dock de volta com o ponteiro.
- Toque esconde o ponteiro; mexer o mouse ou o touchpad o traz de volta.
- Rotação: no Chromebook (Akali360) os retratos vinham trocados; medido no aparelho, `left-up` passa a `_270` e `right-up` a `_90`.
- Campos de texto: foco reaproveitável no mide-ui (`FocusAnim`, publicado no mide-ui `9a0907f`): clicar dá o foco, clicar fora tira, transição de 220 ms ao entrar e sair, cursor aceso por 1 s ao ganhar o foco e depois piscando. Vale para os campos dos apps, a busca, a tela de login e a de bloqueio (que antes tinham o foco sempre e sem efeito); a busca do Launchpad usa o mesmo `FocusAnim`.
- `data/mide-update`: apaga `target/debug` e a compilação de release antes de compilar (o disco enchia); `--all` também atualiza a tela de login (pede a senha); `--login` só a tela de login.
- `data/mide-sem-suspensao` (sudo): a tampa, o botão de ligar e a tecla de suspender não mandam dormir (`/etc/systemd/logind.conf.d/60-mide-sem-suspensao.conf`).
- Testes: `cargo test` ok (todos os testes, nenhuma falha); clippy sem aviso nas linhas mudadas (o projeto tem 272 avisos antigos); mide-ui `cargo test` 120 ok. O usuário confirmou na sessão o foco dos campos e a dock; os gestos na tela, a visão das janelas com o × e a borda de baixo curta faltam conferir no aparelho.

## v0.10.41: mais do iPadOS no modo tablet (2026-11-01)

- Borda de baixo: deslizar 60 pontos na horizontal troca de app (para a direita, o app usado antes; para a esquerda, volta), como no iPad.
- Pinça com quatro ou cinco dedos na tela: com os dedos a 60% da abertura inicial, o launcher abre (a tela de início do iPad); o deslizar em andamento para.
- Sem barra de título no modo tablet (com `[tablet] maximize_windows`): as janelas maximizadas ficam sem a barra do mide (`state::TABLET_BARLESS`, lido por `bar_height_for`), e as já maximizadas se refazem ao entrar e ao sair do modo (`touch::refill_maximized`); ao maximizar no modo, o `fill_area` já não reserva a barra.
- Testes: unidade `pinca_de_quatro_dedos`; `cargo test` ok; clippy sem aviso nas linhas mudadas. Falta o usuário conferir no aparelho.

## v0.10.42: tela congelando no Chromebook (2026-11-01)

- Relato do usuário: "tá congelando toda hora". No log, o vigia mostrou o laço do compositor parado no canal de controle e centenas de "controle: falha ao responder: Broken pipe" por minuto; o sistema continuou de pé (journal até 11:40) com o compositor parado desde 10:44.
- Causa: a barra desiste da pergunta ao compositor em 300 ms; cada desistência virava WARN, e todo WARN fazia `fsync` do `mide.log` no laço do compositor (eMMC lento, pior durante compilações). Mais lentidão, mais desistências: a tela parava.
- Correção: `fsync` só para ERROR (`platform/logging.rs`); cliente que desistiu (BrokenPipe, ConnectionReset, tempo esgotado) vai para DEBUG; esperas do canal de controle no laço caem de 200/500 ms para 50/100 ms (`compositor/control.rs`).
- Testes: `cargo test` ok, clippy sem aviso novo. Falta o usuário conferir no Chromebook com a v0.10.42.

## v0.10.43: mide-update sem apagar o mide em uso (2026-11-01)

- Relato do usuário no Dell (v0.10.41 com o `mide-login`): a senha passa, a tela fica preta e volta ao login. Os logs do Dell ainda não chegaram; no projeto apareceu um defeito que dá esse sintoma: desde a v0.10.40, o `mide-update` rodava `cargo clean --release` antes de compilar, apagando o `target/release/mide` que o `mide-session` usa; com a compilação falhando ou interrompida, a sessão ficava sem o compositor.
- Agora o `mide-update` apaga só os intermediários (`deps`, `build`, `.fingerprint`, `incremental`, `examples`) e deixa os programas prontos até o cargo trocá-los.
- Falta: confirmar a causa no Dell com o `session.log` e o journal do greetd.

## v0.10.44: controles da janela no modo tablet, como no iPadOS 26 (2026-11-01)

- Último item do plano `docs/tablet-ipados.md`: no modo tablet sem barra de título, deslizar do meio da borda de cima para baixo mostra, por 4 s, a faixa com os botões da janela em foco (fechar, minimizar, tela cheia) por cima dela (`touch::Edge::TopCenter`, `State::tablet_strip`). Tocar e soltar no meio de cima continua sendo um toque na barra (menus do app). A faixa reaproveita o desenho e os cliques da barra revelada da tela cheia; arrastar o vazio dela não move a janela.
- Testes: `bordas_dos_gestos` com o meio de cima; `cargo test` ok; clippy sem aviso nas linhas mudadas. Falta o usuário conferir no Chromebook.

## v0.10.45: quatro dedos na tela abrem o mosaico (2026-11-01)

- Relato do usuário no Chromebook: "não está funcionando o mosaico, apenas o launchpad". No log, todo gesto de vários dedos saía como "gesto de 3 dedos": os dedos não encostam juntos, o gesto começava no terceiro e o quarto já não mudava nada.
- Agora o quarto dedo que chega até 250 ms depois do terceiro cancela o gesto de três (o launcher que começava a subir volta) e começa o de quatro (visão das janelas, troca de app pelos lados). O centro dos dedos é refeito quando um dedo entra, sem salto.
- Testes: `cargo test` ok, clippy sem aviso novo. Falta o usuário conferir no aparelho.

## v0.10.46: diagnóstico curto da tela de login (2026-11-01)

- O usuário, preso no console de texto do Dell, não conseguia digitar o comando longo de diagnóstico. `data/mide-login-diag` junta tudo em `~/login-falhou.txt` (versão, compositor compilado, sessões, `session.log`, greetd, erros do mide), mostra o resumo e diz o que fazer quando o `target/release/mide` não existe.

## v0.10.47: teclado na tela na senha e Ctrl+Alt+F3 no estilo Mac (2026-11-01)

- Pedido do usuário: no modo tablet, o teclado na tela não aparecia para digitar a senha. Com a tela bloqueada (bloqueio e tela de login), a camada `mide-keyboard` agora é desenhada por cima da tela de bloqueio e é a única que recebe o toque e o ponteiro (`input::osk_layer_under`); o foco do teclado continua no campo de senha. O modo de login também abre o `mide-keyboard`, e o `mide-login-install` copia o programa.
- Ctrl+Alt+F1…F12 pelas teclas físicas no estilo Mac: o Alt físico vira Ctrl (⌘), o xkb não entregava o `XF86Switch_VT` e a tela de login prendia o usuário (no Dell, só Ctrl+Windows+F3 funcionava).
- Testes: `cargo test` ok, clippy sem aviso nas linhas mudadas. Falta o usuário conferir: senha com o teclado na tela no modo tablet (bloqueio e login) e Ctrl+Alt+F3 com o estilo Mac.

## v0.10.48: tela de login sem sessão quebrada e mide no PATH (2026-11-01)

- Causa do login que voltava ao greeter no Dell: a entrada `mide-dev.desktop` apontava para `/home/fabio/Projetos/projeto_de/data/mide-session`, pasta antiga do projeto. O greetd abria a sessão e ela fechava na hora (o `session.log` não era reescrito), e o greeter lembrava dessa escolha.
- A tela de login agora ignora sessões cujo `Exec` aponta para um caminho que não existe (não aparecem na lista) e o "entrar automaticamente" também as pula.
- `data/mide-login-install` copia todos os programas do mide para `/usr/local/lib/mide-login`, cria links deles em `/usr/local/bin` (PATH), instala `mide-session` e a entrada `/usr/share/wayland-sessions/mide.desktop`; `--uninstall` desfaz tudo isso.
- Testes: `cargo test --bin mide-login` ok (5/5, com teste novo para o caminho inexistente). Falta o usuário rodar `sudo data/mide-login-install` e conferir o login no Dell.

## v0.10.49: foco em pilha, modo desktop ou tablet, barra do seletor e tema do launcher (2026-11-01)

- Pilha de foco no modo desktop: a janela que ganha o foco vai para o topo de uma pilha. Ao fechar, minimizar ou esconder a janela em foco, o foco vai para a próxima da pilha que ainda está na tela (`state.focus_stack`, `wm::focus_successor`, `wm::move_focus_from`).
- Modo de uso escolhido em Configurações → Modo tablet, com `[tablet] mode`: `auto` (a chave da tela decide, como antes), `desktop` (sempre desktop, mesmo com a tela dobrada) ou `tablet` (sempre o modo iPadOS). Aplica na inicialização e ao recarregar a configuração (`touch::apply_tablet_mode`).
- Launcher (Command+Espaço, `mide-search`) segue o tema claro/escuro e a cor de destaque do sistema; antes saía sempre claro.
- Hover da linha de usuário (Configurações → Usuários e grupos) vai até a borda do cartão na primeira e na última linha (faltava uma faixa de 6 pontos sem cor).
- Teclado na tela nas telas de login e bloqueio: a causa era o `mide-ui` antigo do clone local, que não avisava o campo de senha ao compositor. O `mide` já compila com o `mide-ui` 9a0907f, que avisa (text-input v3). Para valer, rode `sudo data/mide-login-install` (copia os programas para `/usr/local/lib/mide-login`).
- Barra do seletor de arquivos (`mide-ui`, `chooser.rs`): usa a mesma barra do Arquivos (`ui.toolbar`) e busca de 200 pontos, em vez de uma linha de formulário. Sai no `mide` quando o `mide-ui` for publicado.
- Não feito nesta versão: distorção do zoom no editor de screenshot (não reproduzida com a sonda de escala e recorte; falta o passo a passo de quem vê o erro) e revisão dos gestos do modo tablet contra o iPadOS.
- Testes: `cargo check` dos programas mexidos ok. Falta o usuário testar no Chromebook: modo desktop/tablet, foco ao fechar janelas, teclado no login e no bloqueio.

## v0.10.50: espaços que sobravam no seletor e nos cartões (2026-11-01)

- Relato do usuário com fotos: o seletor de arquivos tinha uma faixa vazia acima da barra (a linha do título ocupava a largura toda) e uma sobra à direita do "Abrir"; nas Configurações, o destaque das linhas (Wi-Fi, Rede, Usuários e grupos) não chegava à borda de cima do cartão.
- Causas e correções no mide-ui: (1) o título do seletor fica no alto da barra lateral e a barra de ferramentas começa no topo; (2) botões dentro de `ui.sized` passam a ter a largura pedida (antes ficavam do tamanho do texto e `push_right` deixava a sobra), e o novo `ui.button_width` mede o texto para alinhar à direita sem sobra (Cancelar/Abrir do seletor, "Adicionar usuário…"); (3) o cartão (`ui.card`) desenhava o conteúdo numa imagem que começava 6 pontos abaixo da borda e recortava o destaque da primeira linha; agora a imagem começa na borda.
- Teste: coordenada do "Gravar…" do diálogo de atalho em `tests/ui/11-configuracoes.sh` (o botão foi para a direita). Conferido por captura: seletor, linha de usuário, Rede.
- Bateria (seções afetadas, 2026-11-02): coordenadas acertadas no `15-editor` (Abrir… do seletor), `27-seletor-portal` (linhas da lista e botão principal) e `32-instalar-appimage` (o menu do launcher ganhou "Área de trabalho" na v0.10.36 e a Lixeira desceu); `11`, `15`, `27` e `32` passam inteiras. "Desktop" das Configurações (modo tablet) virou "Desktop mode", porque o mesmo texto já era "Área de trabalho" no Arquivos (o teste de consistência das traduções pegou). Falhas que ficam e acontecem também sem estas mudanças: a prévia da dock (08), o ponteiro agitado (14), a grade do terminal com a fonte daqui (24), o LibreOffice (43) e os apps GTK que não abrem no D-Bus isolado quando a bateria roda de dentro do VS Code (04 calculadora, 49 e o teclado da 48).

## v0.10.51: zoom do editor de capturas sem distorção (2026-11-02)

- Relato do usuário: com Ctrl+roda, a imagem do editor de capturas esticava e perdia a proporção. Causa: a imagem mostrada era guardada pelo tamanho da área na tela, e não pelo pedaço da captura que aparece; com o zoom mudando, ela não era refeita e era esticada para caber.
- Agora a imagem mostrada é refeita a partir do pedaço visível da captura (`view_image`): com aumento, desenho bilinear com a mesma escala nos dois eixos; com redução forte, recorte e redução de qualidade. O quadrado vermelho de 100x100 do teste novo (`zoom_mantem_a_proporcao`) continua quadrado do zoom 1 ao 4,5 (até 300% e além).
- Testes: `cargo test --bin mide-screenshot-editor` ok (10/10).

## v0.10.52: foco volta à janela anterior ao fechar (2026-11-02)

- Pedido do usuário: ao fechar a janela em foco, o foco tem de ir para a janela que estava antes dela. A pilha de foco da v0.10.49 só agia se o teclado ainda estivesse na janela fechada; quando o cliente já tinha saído (foco vazio ou numa superfície morta), nada recebia o foco. Agora `wm::move_focus_from` também age nesses casos, traz a próxima janela da pilha para a frente e registra "foco: passa para a próxima janela da pilha (título)".
- Teste novo na seção `05-varias-janelas`: clicar no Terminal e na Calculadora e fechar a Calculadora com Alt+F4 devolve o foco ao Terminal.

## v0.10.53: rolar com o dedo e buscar puxando o launcher (2026-11-02)

- Revisão dos gestos do modo tablet contra o iPadOS (`docs/tablet-ipados.md`): faltavam rolar listas com um dedo nos apps do mide e o gesto de puxar para baixo para buscar.
- Rolar com o dedo: nos apps do mide-ui (onde o toque vira ponteiro), arrastar na vertical rola o conteúdo em vez de selecionar, com o conteúdo seguindo o dedo; ao soltar rápido, a rolagem continua e desacelera (inércia, como no iPad); um toque novo para. Fica de fora a barra de título, as bordas de redimensionar, as camadas do shell, a tela bloqueada e o editor de capturas (lá arrastar desenha). Segurar para o botão direito não vale durante a rolagem.
- Launcher: puxar com o dedo para baixo na grade (sem pasta aberta, fora do modo de edição) abre a busca (`mide-search`), como o deslizar para baixo da tela inicial do iPad.
- Testes: `cargo test` ok; seção 48 da bateria acertada para o mapeamento de rotação da v0.10.40 (`left-up` = 270°). Falta o usuário conferir no Chromebook: rolar com o dedo no Arquivos, nas Configurações e no Code, a inércia e o puxar para baixo no launcher.

## v0.10.54: Code com respiro nas bordas e completar ao digitar (2026-11-02)

- Pedido do usuário com fotos: as abas encostavam no texto, o "+" das abas colava na borda direita e entre a gaveta do projeto e os números de linha não havia o mesmo espaço da esquerda da gaveta. Agora há 8 pontos entre a gaveta e o editor (o mesmo recuo da esquerda), 12 à direita das abas e 6 entre as abas e o texto.
- Completar ao digitar: a lista abre sozinha enquanto se digita (letras, depois de `.`, `->`, `::` e `$`; não dentro de números), com as sugestões do servidor de linguagem primeiro e depois as palavras-chave e tipos da linguagem e as palavras do próprio arquivo (sem servidor, a partir de duas letras). Tab vai para a próxima sugestão, Shift+Tab para a anterior, Enter confirma e Esc fecha; a lista acompanha a palavra e fecha quando nada mais casa.
- Servidores padrão também para PHP (`intelephense --stdio` e `phpactor language-server`); linguagens que faltam no `code-servers.toml` do usuário ganham os padrões, e o primeiro servidor instalado é o escolhido.
- Testes: `cargo test --bin mide-code` ok (testes novos `completar_abre_ao_digitar` e `palavras_do_arquivo_e_da_linguagem`). Falta o usuário conferir na sessão, com o servidor de linguagem do projeto dele.

## v0.10.55: visão das janelas pela tela de toque e voltar do Android (2026-11-02)

- Relato do usuário no Chromebook: faltava abrir as janelas abertas como no iPad/Android, os quatro dedos na tela nunca funcionavam (no touchpad sim) e faltava um "voltar" como o do Android.
- Subir da borda de baixo e parar: o tremor do dedo parado reiniciava a contagem do "parado" a cada passo de 2 pontos e a visão das janelas nunca abria; agora passos menores que 8 pontos se juntam e não contam como movimento.
- Quatro dedos na tela: o gesto virava de quatro dedos (log "quarto dedo"), a visão abria e fechava em 0%, porque o quarto dedo chegava ~140 ms depois do terceiro e o caminho já feito era jogado fora. Agora o caminho médio de cada dedo desde onde foi visto passa ao gesto de quatro.
- Voltar como no Android: deslizar da borda esquerda ou direita (14 pontos) para dentro e soltar depois de 70 pontos fecha a visão das janelas ou o launcher e, fora deles, manda a tecla Voltar (XF86Back) ao app; o Arquivos passou a entender as teclas Voltar e Avançar.
- Testes: `bordas_dos_gestos` com as bordas laterais; `cargo test` ok; clippy sem aviso nas linhas mudadas. Falta o usuário conferir no aparelho. Fica para depois: a setinha do Android durante o voltar.

## v0.10.56: menos consumo de bateria (2026-11-02)

- Relato do usuário no Chromebook: a bateria mostrava bem menos tempo que no GNOME (8 h). A estimativa estava certa (dados do EC: 7,4 W com compilação rodando; parado, ~5,9 W); o que gastava eram despertares à toa (medidos em 60 s parado: compositor 6.124, barra 3.718, teclado na tela 3.996, dbus-daemon 5.429).
- Barra: a leitura do estado (som, Wi-Fi, Bluetooth, brilho, cabo; uns 15 programas externos por leitura) passa de 2 em 2 s para 2 s só com um painel aberto e 10 s no resto (`status_fast`); a ação e a abertura de painel continuam lendo na hora.
- Teclado na tela: o relógio de 16 ms só roda enquanto o teclado desliza ao aparecer (antes, sempre, mesmo escondido).
- mide-ui `71e5592`: relógio do app sob demanda (16 ms animando; parado, no próximo quadro agendado ou 1 vez por segundo, em vez de 25) e campos em foco pedindo quadro só nas trocas do cursor (`FocusAnim::next_change`, `Ui::keep_focus_anim`); antes um campo em foco redesenhava o app a cada 16 ms, inclusive na tela de bloqueio.
- Testes: `cargo test` do mide e do mide-ui ok; clippy sem aviso nas linhas mudadas. Falta o usuário comparar a estimativa da bateria. Efeito: com os painéis fechados, Wi-Fi/Bluetooth mudados por fora aparecem na barra em até 10 s.

## v0.10.57: ponteiro escondido de verdade no toque (2026-11-02)

- Pedido do usuário: no modo tablet, a seta do mouse aparecia ao tocar a tela. O toque escondia o ponteiro, mas os apps que recebem o toque como ponteiro (partes do mide e apps do mide-ui) pediam o cursor de novo e a seta voltava. Agora, depois de um toque, os pedidos de cursor dos apps ficam guardados (`State::touch_hid_cursor`) e só valem quando o mouse ou o touchpad se mexem (`input::show_pointer`).
- Desligamento com 38% no Chromebook: não foi o mide. O serviço `cros-ec-battery` (kit chromebook-linux-fixes, fora do projeto) desliga com tensão abaixo de `POWEROFF_MV_PER_CELL` (3400 mV × 3 células = 10,2 V); com o notebook gastando ~7 W, a 38% a tensão cai até aí. Sugerido ao usuário baixar para 3200 em `/etc/default/chromebook-linux-fixes`.
- Testes: `cargo test` ok, clippy sem aviso nas linhas mudadas. Falta o usuário conferir no aparelho.

## v0.10.58: Code com ícones de arquivo, selos por tipo e documentação no completar (2026-11-02)

- Pedido do usuário com fotos: o completar tinha um ícone só para tudo, abria a partir de duas letras e não mostrava documentação; os arquivos PHP (e outros) da árvore não tinham ícone próprio.
- Árvore do projeto com os ícones do Material Icon Theme (MIT): um por linguagem, nome de arquivo (`composer.json`, `Cargo.toml`...) e nome de pasta (`src`, `public`...), com as versões para o tema claro. O `data/code-icons/gen.py` lê um clone do tema e gera `src/code/file_icons_gen.rs` (877 ícones, 1.382 extensões, 1.143 nomes de arquivo, 933 pastas) e copia os SVGs para `data/code-icons/svg`; os ícones vão embutidos no programa e são escritos em `~/.cache/mide/code-icons-<versão>/` na primeira vez (`mide::code::icons`).
- Completar: selo colorido com símbolo branco para cada tipo do LSP (função, método, variável, campo, classe, estrutura, interface, módulo, enumeração, constante, palavra-chave, trecho, cor, arquivo, pasta, evento, operador, parâmetro de tipo, texto), desenho próprio; o tipo aparece à direita quando o servidor não manda detalhe. Palavras-chave e tipos da linguagem e palavras do arquivo também ganham o selo deles.
- Documentação ao lado da sugestão escolhida (à direita, ou à esquerda se não couber), com o detalhe em negrito e o texto do markdown limpo; sem documentação na lista, o Code pede ao servidor (`completionItem/resolve`). Trechos (snippets) do LSP: o cliente avisa que aceita, as marcas `${1:...}`/`$0`/escolhas viram texto e a primeira parada fica escolhida; sem documentação, o painel mostra o trecho.
- Preferências → nova seção do completar: "Sugerir ao digitar", "Letras antes de sugerir" (1 a 5, padrão 1) e "Mostrar a documentação ao lado da sugestão" (`auto_complete`, `complete_min_chars`, `complete_docs` no `code.toml`).
- Servidores de linguagem prontos para todas as linguagens que o Code conhece, bastando o programa estar no PATH: além dos de antes, pyright/basedpyright, vtsls, jdtls, kotlin-language-server, sourcekit-lsp, csharp-ls/OmniSharp, vscode-html/css/json-language-server, yaml-language-server, taplo, marksman, lua-language-server, ruby-lsp/solargraph, sqls, docker-langserver e lemminx. Os padrões que faltam no `code-servers.toml` do usuário entram sozinhos, menos para linguagens que ele atende com um servidor próprio.
- Testes: `cargo test` ok (novos: tabelas de ícones ordenadas, ícones de arquivo e pasta, selos SVG válidos, abrir trechos); conferido por captura com um servidor de linguagem falso (selos, documentação depois do resolve e o trecho `if` com a parada escolhida).

## v0.10.59: Code com assinatura, renomear, formatar, ações de código, símbolos e dicas em linha (2026-11-02)

- Passo 1 do escopo E14 (recursos de editor do VS Code e do Zed), pelo servidor de linguagem:
  - Ajuda de assinatura: ao digitar `(` ou `,` (e Ctrl+Shift+Espaço), a assinatura aparece em cima da linha com o parâmetro atual destacado (`ui.code_spans`, novo no mide-ui) e a documentação dele e da função; some com `)`, ao sair da linha ou com Esc.
  - Renomear símbolo (F2): pede o nome novo e aplica as trocas do servidor em todas as abas abertas (com desfazer) e nos arquivos fechados, direto no disco.
  - Formatar documento (Ctrl+Shift+I) e "Formatar ao salvar" nas Preferências (grava sem formatar se o servidor não responder em 1,5 s).
  - Ações de código (Ctrl+.): a lista do servidor (correções rápidas, organizar imports...), com as trocas aplicadas, o comando rodado no servidor (`workspace/executeCommand`) e os detalhes pedidos quando faltam (`codeAction/resolve`); o servidor também pode mandar trocas sozinho (`workspace/applyEdit`).
  - Ir para símbolo (Ctrl+R): os símbolos do arquivo em árvore, com os selos do completar e busca aproximada; o caminho dos símbolos em volta do cursor aparece na barra de status ("Classe › método"), como os breadcrumbs.
  - Dicas em linha (tipos, nomes de parâmetro), numa cápsula cinza que empurra o resto da linha; o cursor, a seleção e o clique pulam por cima (`TextAreaLook::inlays`, novo no mide-ui). Interruptor nas Preferências.
  - O cliente responde ao `workspace/configuration` por seção (base para as configurações do Zed, passo 2) e guarda o que o servidor sabe fazer (`caps`).
- Testes: `cargo test` ok (novos: trocas aplicadas de trás para frente, `WorkspaceEdit` nos dois formatos, seção da configuração, busca aproximada, dicas em bytes); conferido por captura com um servidor de linguagem falso (assinatura, ações aplicadas sem quebrar a linha, renomear, lista de símbolos, dica `: int` e o caminho na barra).

## v0.10.60: Code com paleta de comandos, problemas, dica do ponteiro, Git na margem, ícones nas abas e trechos (2026-11-02)

- Continuação do passo 1 do escopo E14:
  - Paleta de comandos (Ctrl+Shift+P, menu Visualizar): todos os comandos dos menus com o menu de origem e o atalho, com busca aproximada.
  - Problemas (Ctrl+Shift+M, menu Navegar): erros e avisos de todas as abas abertas, erros primeiro; Enter ou clique vai até o lugar.
  - Documentação ao parar o ponteiro 0,7 s sobre um símbolo (`textDocument/hover`), num painel de vidro perto do ponteiro; some ao mexer.
  - Git na margem: linhas novas em verde, mudadas em azul e um triângulo vermelho onde linhas foram apagadas, comparando com o último commit (`git show HEAD:`) com um diff de linhas próprio (`mide::code::gitdiff`); marcas desenhadas pelo mide-ui (`Decorations::gutter`, novo).
  - Ícones de arquivo nas abas (`ui.tab_bar_icons`, novo no mide-ui), os mesmos da árvore.
  - Completar com busca aproximada (as letras em ordem, em qualquer lugar): os que começam com o digitado primeiro, na ordem sugerida pelo servidor (`sortText`, `filterText`).
  - Trechos (snippets) do usuário em `~/.config/mide/code-snippets/<linguagem>.json` (e `snippets.json` para todas), no formato do VS Code e do Zed, com a descrição ao lado; relidos ao salvar um arquivo de trechos. As extensões (passo 3) entram pela mesma pasta `snippets/`.
  - Bases para os passos 2 e 3: `mide::code::jsonc` (JSON com comentários e vírgulas sobrando, como o `settings.json` do Zed) e `mide::code::extensions` (manifesto `extension.toml` do Zed lido de `~/.local/share/mide/code/extensions/`).
- Testes: `cargo test` ok (novos: JSON com comentários, trechos no formato do VS Code, manifesto do Zed, diff de linhas); conferido por captura (ícones nas abas, Git na margem, trecho do usuário com a descrição, paleta).

## v0.10.61: Code lê as configurações do Zed (2026-11-02)

- Passo 2 do escopo E14: quem vem do Zed não configura de novo. O Code lê `~/.config/zed/settings.json` (JSON com comentários, `mide::code::zed`), com o interruptor "Usar as configurações do Zed" nas Preferências (aparece quando o arquivo existe; ligado por padrão):
  - `lsp.<servidor>`: caminho do programa e argumentos (`binary.path`, `binary.arguments`), ambiente (`binary.env`), `initialization_options` (mandadas no `initialize`) e `settings` (respondidas no `workspace/configuration` por seção e mandadas no `workspace/didChangeConfiguration`). Servidor que o mide não conhece entra com o caminho dado, para as linguagens que o `languages` liga a ele. Nomes do Zed com outro programa no PATH são traduzidos (`json-language-server` → `vscode-json-language-server`, `pyright` → `pyright-langserver`...).
  - `languages.<Nome>.language_servers`: a ordem de preferência por linguagem; `!nome` desliga o servidor naquela linguagem.
  - Na primeira vez (antes de existir o `code.toml` do mide): fonte e tamanho do editor, `tab_size`, `hard_tabs`, `format_on_save`, `inlay_hints.enabled`, `show_completions_on_input`, `show_completion_documentation`, números de linha e o modo claro/escuro.
  - `keymap.json`: os atalhos de uma tecla do contexto do editor (ou geral) cujas ações o Code tem (`editor::Rename`, `command_palette::Toggle`, `editor::Format`, `file_finder::Toggle`, `outline::Toggle`, `pane::SplitRight`... mais de 30) valem no Code.
- Testes: `cargo test` ok (novos: servidores, ordem por linguagem e editor vindos do Zed; atalhos do `keymap.json`); conferido com um cenário em que o `intelephense` do `settings.json` aponta para o servidor de teste e o completar responde.

## v0.10.62: Code usa as extensões do Zed (temas, ícones, trechos e linguagens) (2026-11-02)

- Passo 3 do escopo E14: extensões do Zed sem código, lidas da pasta do mide (`~/.local/share/mide/code/extensions/<id>/`) e, só para leitura, das instaladas no próprio Zed (`~/.local/share/zed/extensions/installed/`), com o manifesto `extension.toml` (`themes`, `icon_themes`, `languages`, `snippets`, servidores e gramáticas):
  - Temas de cores (`themes/*.json` das extensões e `~/.config/zed/themes/`): o editor ganha o fundo, o texto, a margem, os números e a linha atual do tema, e o realce usa as cores de sintaxe dele (comentário, texto, número, palavra-chave, tipo, função, propriedade, marcação); o que o tema não tem fica com a cor do mide. A área de texto do mide-ui aceita cores próprias (`TextAreaLook::colors`, novo).
  - Temas de ícones (`icon_themes/*.json`, como o Catppuccin Icons): ícones por nome de arquivo, extensão e nome de pasta (aberta e fechada), na árvore e nas abas; temas com versões clara e escura seguem o tema do mide.
  - Seletores "Tema de cores" e "Tema de ícones de arquivo" nas Preferências (o primeiro de cada lista é o do mide: as cores dele e o Material Icon Theme).
  - Trechos das extensões (`snippets/` e o `snippets` do manifesto) entram no completar junto com os do usuário.
  - Linguagens das extensões que o mide não conhece (`languages/<nome>/config.toml`: nome, `path_suffixes`, `line_comments`) passam a ser reconhecidas pelo nome do arquivo, com o realce da família do comentário e o servidor de linguagem pelo id; extensões compostas (`blade.php`) vêm antes da simples.
- Testes: `cargo test` ok (novos: tema de cores e tema de ícones no formato do Zed); conferido por captura com o tema Tailwind e os ícones Catppuccin copiados das extensões do Zed do usuário.

## v0.10.63: Code com realce por tree-sitter das gramáticas do Zed (2026-11-02)

- Passo 4 do escopo E14: o realce usa o tree-sitter (`tree-sitter` 0.25 com o recurso `wasm`, decisão do P1) com as gramáticas que as extensões do Zed trazem já compiladas em WebAssembly (`grammars/<nome>.wasm`) e as consultas delas (`languages/<x>/highlights.scm`), também as das extensões instaladas no próprio Zed (php, html, toml, xml, sql, graphql, dockerfile, prisma, scss, csv, hcl...). `mide::code::syntax` acha a gramática pelo nome da linguagem, carrega uma vez por linguagem, transforma as capturas (`keyword`, `function.method`, `string.special`...) nos tipos de realce do mide e deixa os trechos sem sobreposição (o de dentro vale). Linguagem sem gramática nas extensões continua com o realce próprio. As cores seguem o tema escolhido (v0.10.62).
- O motor de WebAssembly (wasmtime, que vem com o tree-sitter) é o mesmo que o passo 5 usa para as extensões com código.
- Testes: `cargo test` ok (novos: capturas viram tipos, trechos sem sobreposição e a gramática PHP do Zed em WebAssembly, quando instalada na máquina).

## v0.10.64: Code roda as extensões do Zed com código (WebAssembly) (2026-11-02)

- Passo 5 do escopo E14: o mide é o "host" da interface das extensões do Zed (`zed:extension`, WIT `since_v0.6.0`, a das extensões feitas com `zed_extension_api` 0.6 e 0.7; os `.wit` são da API de extensões do Zed, Apache-2.0, copiados sem mudança em `data/zed-extension-api/` com a licença; o host em `mide::code::wasm_ext` é escrito do zero), com o wasmtime 29 (modelo de componentes e WASI 0.2, a mesma versão do tree-sitter).
  - O que a extensão pode pedir ao editor: configurações (`get-settings`, lidas do `settings.json` do Zed), baixar arquivos (com `gzip`, `tar.gz` e `zip`), tornar executável, lançamentos do GitHub, `fetch` HTTP, rodar programas, a plataforma, o Node.js (o do sistema ou o que o Zed baixou) e o npm (versão mais nova, instalada e instalar), além da pasta do projeto (ler arquivos, `which`, ambiente). Cada extensão tem a própria pasta de trabalho em `~/.local/share/mide/code/extensions/work/<id>/` (aberta como `.` no WASI, com `PWD`, como no Zed), sem mexer nas pastas do Zed.
  - O que o Code pede à extensão: o comando do servidor de linguagem, as `initialization_options` e as configurações do servidor.
  - No Code: linguagem sem servidor no PATH pergunta (uma vez) à extensão que a atende (`[language_servers]` do manifesto), numa thread à parte com o aviso "Preparando o … pela extensão …"; o servidor devolvido entra na frente da lista e as abas da linguagem abrem nele. Os servidores rodando passaram a ser identificados pelo programa e pelos argumentos (dois servidores podem usar o mesmo `node`), e a barra de status mostra o nome do servidor.
- Conferido na máquina do usuário: a extensão PHP instalada no Zed rodou no mide, instalou o intelephense pelo npm na pasta de trabalho do mide e o Code abriu o `.php` com ele (diagnósticos do intelephense na tela). Teste manual `extensao_php_do_zed` (`cargo test -- --ignored`); `cargo test` ok.

## v0.10.65: loja de extensões do Code (2026-11-02)

- Passo 6 (último) do escopo E14: Visualizar → Extensões… (Ctrl+Shift+X) busca no registro público das extensões do Zed (o mesmo que o Zed usa), mostra nome, descrição, autores, repositório, downloads e a situação (versão, instalada, instalada no Zed, atualizar, não suportada), e instala, atualiza e remove (`mide::code::store`). O pacote vem já compilado (gramáticas e `extension.wasm`) e vai para `~/.local/share/mide/code/extensions/<id>/`; só entram as extensões da interface que o mide roda (até a 0.7.0). A busca e o download rodam em segundo plano; ao terminar, temas, trechos e servidores são lidos de novo (linguagens novas na próxima vez que o Code abrir).
- Conferido por captura: busca por "ruby", Instalar (a extensão Ruby com gramáticas e `extension.wasm` instalada) e a troca para Remover. `cargo test` ok (novo: versões e compatibilidade).

## v0.10.66: Code com abas tradicionais, painel de símbolos, faixa do caminho e servidores achados sozinhos (2026-11-03)

- Pedidos do usuário com fotos depois de testar a v0.10.65 na sessão:
  - **Servidores de linguagem achados sozinhos:** na sessão gráfica o PATH não tem o `nvm` (nem npm global, cargo, go, composer...), e o intelephense e o npm não eram achados ("intelephense não disponível", "npm: No such file or directory"). O Code procura também nessas pastas (`config::extra_dirs`: a versão mais nova do `nvm`, `~/.local/bin`, `~/.cargo/bin`, `~/go/bin`, composer, pnpm, bun, deno, pyenv/rbenv, os servidores que o Zed baixou em `~/.local/share/zed/languages/*` e os que o mide instalou) e roda os servidores com essas pastas no PATH. Servidor feito em JavaScript que não existe na máquina (vtsls, typescript-language-server, os do VS Code para HTML/CSS/JSON, yaml, bash, intelephense, pyright, docker) é instalado sozinho pelo npm em `~/.local/share/mide/code/servers/`, como o Zed faz. As extensões com código também acham o Node e o npm assim. O arquivo de servidores do usuário manda no que ele escreveu, e o resto vem dos padrões (também ao salvar o arquivo, não só ao abrir).
  - Para PHP, a extensão que define a linguagem (a do PHP) vem antes das que só ajudam nela (o Emmet também atende PHP).
  - **Criar arquivo com caminho**, como no VS Code: "html/index.html" cria a pasta `html` e o arquivo dentro (`create_with_path`).
  - **Abas sempre**, mesmo com um arquivo só, no **visual tradicional** dos editores (`ui.editor_tabs`, novo no mide-ui): alinhadas à esquerda, do tamanho do nome, a ativa com o fundo do editor e uma linha na cor de destaque, × à direita e um ponto quando há mudanças; a aba escolhida no tema escuro não some mais (antes o nome escuro ficava sobre a cápsula escura).
  - **Respiro em volta do editor** (à direita e embaixo).
  - **Faixa do caminho** em cima do texto (pastas › arquivo › classe › método, com o ícone do arquivo) e **painel de símbolos** à direita, como o outline do Neovim e do Zed: árvore com os selos de cada tipo, o símbolo do cursor escolhido, clique leva até ele; aparece quando há servidor de linguagem para o arquivo; botão na barra e itens em Visualizar.
  - **Botões da barra de ferramentas menores** em todos os apps do mide-ui (30 de altura, 32 por botão, ícone de 16; `TOOLBAR_SEG` público para os apps calcularem o espaço).
  - Nas Preferências do Code, os servidores de linguagem ficam no topo.
- Testes: `cargo test` ok (novo: criar com caminho); bateria das seções do Arquivos, do Editor, das Configurações, da Captura e do Code passando, com as coordenadas acertadas para a barra menor, as abas novas e a faixa do caminho (nos testes do Code o painel de símbolos fica desligado, porque depende de servidor instalado na máquina).

## v0.10.67: Code, correções da revisão do usuário (2026-11-03)

- Revisão do usuário com 9 fotos, registrada em `docs/code-revisao-2026-11-03.md` (a lista de trabalho, com o processo e o resultado de cada item). Feitos nesta versão: o tipo da sugestão sempre na coluna da direita do completar (o detalhe do servidor foi para o painel de documentação, inteiro); a ajuda de assinatura presa à chamada e à aba (antes ficava aberta até em outro arquivo); avisos do servidor encostados à direita do editor, sem rolar o texto (era a causa do "digito e nada acontece": a área rolava para mostrar o aviso inteiro e o texto saía da vista); documentação sempre à direita da lista, estreitando quando falta espaço; os painéis do editor desenhados por último (nada aparece por cima deles); painel de símbolos com a borda arrastável e a largura guardada.
- Testes: `cargo test` ok; conferido por captura com o servidor de linguagem de teste.

## v0.10.68: Code com arquivo de configurações como o do Zed e Preferências em seções (2026-11-03)

- Itens 6 e 7 da revisão do usuário (`docs/code-revisao-2026-11-03.md`): `~/.config/mide/code-settings.json`, um arquivo de configurações que se edita à mão como o `settings.json` do Zed e do VS Code, com as chaves do Zed, todas as opções e todos os servidores padrão, valendo ao salvar (erro com a linha na barra); atalhos no `code-keymap.json` (formato do Zed); "Importar as configurações do Zed" no lugar do interruptor antigo; Preferências com barra lateral de seções (Editor, Completar e código, Painéis, Servidores de linguagem, Extensões, Arquivo de configurações); botão de Extensões na barra (a loja das extensões do Zed); arquivos de configuração abertos como JSON com comentários.
- Testes: `cargo test` ok (novos: ida e volta do arquivo com todas as opções; servidor escrito à mão); bateria do Code (seções 34 e 35) passando.

## v0.10.69: Code fluido ao digitar (2026-11-03)

- Pedido do usuário: lentidão ao escrever código no Code depois das mudanças da v0.10.58 em diante. Medido em release, com um arquivo Rust de 2.864 linhas e um HTML de 1.500 linhas, digitando pelo compositor de teste (tempo do quadro do mide-ui).
- Causas achadas e corrigidas:
  - **Realce do arquivo inteiro a cada tecla, na thread da janela:** 15 ms no realce próprio (Rust) e 290 ms no tree-sitter em WebAssembly (HTML). Agora as cores são feitas numa thread à parte (`mide::code::colorizer`), sempre só da versão mais nova de cada aba; enquanto não chegam, as de antes andam junto com a edição (`shift_spans`), sem piscar. O tree-sitter ficou incremental (reaproveita a árvore anterior com a edição): 290 → 25 ms, fora da janela.
  - **As cores eram montadas antes da tecla:** a primeira passada desenhava o texto novo com as cores velhas e a segunda redesenhava tudo. Agora são montadas no `decorate` da área de texto, depois da tecla (`DocPaint`).
  - **Avisos do servidor recalculados a cada quadro,** contando as linhas do começo do texto para cada um (4,7 ms com 20 avisos): agora uma vez por versão do texto ou lista nova, pela linha.
  - **Painel de símbolos:** copiava a lista inteira e montava o ícone de cada símbolo (com uma consulta ao disco) a cada quadro, 15 ms com 1.500 símbolos; o ícone por tipo fica guardado: 1 ms.
  - **Divisórias** do painel de símbolos, do terminal e da divisão do editor: as sub-áreas do `split` copiavam a área do editor inteira na ida e na volta (3,6 ms por quadro). O mide-ui ganhou `split_divider`/`split_vertical_divider` (só a divisória).
  - **Mensagens ao servidor de linguagem** escritas na thread da janela: o texto inteiro não cabe no buffer do pipe e a janela esperava o servidor ler. Agora uma thread escreve.
  - **Completar:** as palavras do arquivo são filtradas pelo que foi digitado antes de contar.
- No mide-ui (para todos os apps): a imagem do texto da área de texto fica guardada e só é redesenhada quando muda o que ela mostra; as cores são recortadas às linhas à vista por busca binária (5 a 10 ms por quadro antes); a imagem é colada com a cópia rápida (`blit_px`, 6 → 2 ms); as linhas são contadas de novo só se o texto mudou; e a opção `single_pass_edits` (uma passada por tecla, o resto se acerta no quadro seguinte), usada pelo Code.
- Resultado (release, 800x600, máquina carregada): quadro da tecla de uns 34 ms + 15 ms do realce (Rust) e uns 60 ms + 290 ms (HTML) para uns 14 ms nos dois; quadros sem mudança de uns 30 ms para uns 5 ms.
- Testes: `cargo test` (novos: cores acompanham a digitação, acentos, thread devolve só a versão mais nova, edição entre dois textos, cores só do trecho à vista); clippy; conferido em captura (texto digitado com as cores certas, ponto de "modificado" na aba); bateria inteira: 775 ok e 17 falhas, todas nas seções editor (Writer), menu do LibreOffice, teclado na tela e gestos do tablet, que falham igual com o código de antes desta mudança (já vinham quebradas).

## v0.10.70: Terminal translúcido por inteiro (2026-11-03)

- Pedido do usuário: o Terminal precisa ser mais moderno, e a faixa do título opaca impedia isso; com a transparência ligada ele deve ser todo transparente, senão todo opaco.
- A faixa do título, a margem de baixo, a barra de abas e a cápsula da aba ativa passam a usar a opacidade do painel em foco (Preferências → perfil → Opacidade), gravando a transparência no pixel como o fundo dos painéis (antes eram pintadas opacas por cima). Com o vidro ligado, o desfoque vai atrás da janela inteira, com os cantos da janela (antes só atrás da área do texto). Com 100%, tudo continua opaco. O terminal de atalho (F12) não muda.
- Testes: conferido em captura (60% com vidro: título, abas e texto translúcidos; 100%: tudo opaco); seção `terminal-grade` da bateria 5 ok; `cargo test` ok.
- v0.10.71: o clarão do sino visual cobria só a área do texto, e o título e a margem de baixo apareciam como barras de outra cor (foto do usuário). Com um painel só na aba, quem pisca agora é a janela inteira (`window_flash`, por cima do título, das abas e das margens); com a tela dividida e no terminal de atalho, só o painel que tocou o sino. Conferido em captura com o sino tocando sem parar: título e texto no mesmo tom.

## v0.10.72 (2026-11-04): tema tingido pela cor de destaque, branco e preto

- Pedido do usuário (2026-10-29): vidro e transparências com um toque da cor de destaque, como no macOS, e as cores branco e preto na cor de destaque, nos temas claro e escuro.
- **Branco e preto** em Configurações → Aparência → Cor de destaque (`ACCENTS` do mide-ui). O texto e os símbolos por cima da cor de destaque passam a vir de `on_color`: escuro sobre o branco, branco nas outras. Isso vale para os componentes do mide-ui (seleção, botões, menus, roda de cores), a barra superior (menus, painéis, dia de hoje no calendário, botões de mídia, aparelhos), o menu do launcher, os nomes escolhidos na mesa e os menus da tela de bloqueio. O branco no tema claro e o preto no escuro ficam um tom afastados do fundo, para a seleção continuar à vista.
- **Vidro tingido**, com o interruptor "Tingir o vidro com a cor de destaque" em Aparência (`[appearance] tint`, ligado por padrão):
  - o shader do vidro líquido do compositor (dock, barra com menu aberto, menus, barras laterais de vidro dos apps) mistura 10% da cor no tema claro e 14% no escuro;
  - no mide-ui, `sidebar_glass`, `sidebar` e `menu` puxam um pouco para a cor; cartões e fundos ficam neutros;
  - o compositor guarda o tingido em memória e só relê no `reload`; trocar a cor ou o interruptor nas Configurações já pede o `reload`. A cor entra na assinatura do desfoque guardado, então o vidro é refeito na hora.
- Testes: capturas com rosa (vidro da dock mais rosado com o tingido ligado, igual ao de antes desligado), branco no escuro, preto no claro e verde no escuro (barra lateral esverdeada); teste de unidade de contraste de todas as cores de destaque e da mistura; `cargo test`; seções `barra`, `dock`, `configuracoes` e `bloqueio` da bateria.

## v0.10.73 (2026-11-05): Padrão (azul) como antes e a interface na cor escolhida

- Pedido do usuário: o vidro tingido da v0.10.72 mudou também o visual padrão. Ele quer o azul como era antes (vidro neutro, claro e escuro originais, seleção azul) e que as outras cores mudem a interface inteira de leve, como os Macs coloridos (verde, roxo...), com as janelas acompanhando a cor.
- **Azul vira "Padrão (azul)"** e não pinta nada: fundo, cartões, barras laterais, menus e vidro ficam com os valores de antes da v0.10.72 (conferido em captura: (30,30,32) no escuro e (246,246,248) no claro).
- **Cores que pintam a interface** (roxo, rosa, vermelho, laranja, amarelo e verde): `mide::kit::ui_tint` e, no `Theme::system`, o fundo das janelas (7%), as barras laterais (10%), os cartões (3%), os menus (6%) e a barra lateral de vidro (12%) misturam a cor; no escuro, 1,4 vez mais. Ganham a cor também a barra de título que o compositor desenha (7% no claro, 10% no escuro), os menus e painéis da barra superior e o vidro do compositor (dock, menus).
- **Grafite, branco e preto** são neutros: mudam só a cor de destaque.
- O interruptor passou a se chamar "Interface na cor de destaque" (`[appearance] tint`, ligado por padrão). Desligado, a cor escolhida fica só nos controles. Uma nota em Aparência explica quais cores mantêm o visual original.
- Testes: capturas com padrão azul (claro e escuro), verde no escuro e roxo no claro; `cargo test`; seções `barra` e `configuracoes`. A barra de título do compositor ficou sem captura: o Mousepad não abriu no teste.

## v0.10.74 (2026-11-05): a cor escolhida em todo o shell, também no tema claro

- Pedido do usuário: a cor só aparecia no tema escuro e faltava na dock. Ela deve refletir em tudo o que é do shell (dock, barra superior, menus de contexto, popovers, janelas), mantendo o vidro com a cor aparente, como nos Macs coloridos. Também no fundo da barra superior, quando ele está ligado.
- **Tema claro:** misturas mais fortes, porque a mesma porcentagem quase não aparece em fundos quase brancos. Fundo 10%, barra lateral 15%, menus 10%, barra lateral de vidro 20%, vidro do compositor 18%.
- **Dock:** véu na cor escolhida por cima do vidro (`mide::kit::TINT_VEIL`, alfa 46), redesenhado na hora quando a cor muda.
- **Barra superior:** o fundo (opção "fundo da barra") mistura 20–22% da cor no degradê de vidro. Menus e painéis (central de controle, calendário) com 10–12%.
- **mide-ui:** o `Theme` guarda a cor (`tint`), e `Theme::tinted` pinta os fundos que eram fixos: menu de contexto e submenus, popovers (com a seta) e os painéis de vidro (`glass_panel`), com 22%.
- **Compositor:** `decorations::tinted` pinta a barra de título das janelas de outros apps, o aviso de volume e brilho, o painel de encaixe e o painel das prévias da dock e do Alt+Tab.
- Notificações, busca e menus da dock já usam o tema e ganham a cor junto. O padrão (azul) segue idêntico ao original: fundo (246,246,248) no claro, conferido em captura.
- Testes: capturas com roxo e verde no claro, roxo no escuro e o padrão azul, com o fundo da barra ligado e o menu da mesa aberto.
- **Mesa:** usava um tema claro fixo (para os nomes brancos dos ícones), e o menu de contexto dela não seguia o escuro nem a cor. Agora segue o tema do sistema com `Window::theme_adjust` (mide-ui), que reaplica um ajuste (os nomes brancos) a cada troca de tema.
- **mide-ui:** os apps abertos também refazem o tema quando "Interface na cor de destaque" é ligada ou desligada (antes, só com o claro/escuro ou a cor de destaque).


## v0.10.75 (2026-11-05): cor mais presente no tema claro

- Pedido do usuário depois de olhar a v0.10.74: mais cor no tema claro e um pouco mais no escuro. Conferido e aprovado por ele antes do commit.
- **Claro:** fundo das janelas 16%, barras laterais 24%, cartões 7%, menus 16%, barra lateral de vidro 30%, menus de contexto e popovers 34%, vidro do compositor 28%, véu da dock 72, fundo da barra superior 32%, painéis da barra 16% e barra de título 19%.
- **Escuro:** fundo 12%, barras laterais 16%, cartões 9%, menus 14%, barra lateral de vidro 20%, menus de contexto e popovers 25%, vidro 18%, véu da dock 52, fundo da barra 25%, painéis 14% e barra de título 16%.
- O véu da dock passou de constante a `mide::kit::tint_veil(dark)`.
- `data/mide-update` aceita `MIDE_UI_PATH=../mide-ui`, para compilar com o mide-ui local e testar uma mudança dele na sessão antes de publicar.

## v0.10.76 (2026-11-05): Player com tela cheia, legendas e faixas de áudio (E12)

- Pedido do usuário: terminar tudo o que estava pela metade antes da instalação. Do Player faltavam tela cheia, legendas e a escolha da faixa de áudio.
- **Tela cheia:** F, duplo clique no vídeo, botão na cápsula e Visualizar → Entrar/Sair da tela cheia; Esc sai. Novo no mide-ui: `ui.set_fullscreen(bool)` e `ui.toggle_fullscreen()`, para qualquer app pedir a tela cheia (como o `NSWindow.toggleFullScreen`).
- **Legendas:** módulo novo `mide::media::subtitles`, escrito do zero: lê SubRip e WebVTT (tira `<i>`, `{\an8}`, entidades; aceita Latin-1 das legendas antigas), acha os arquivos ao lado do vídeo (`filme.srt`, `filme.pt-BR.srt`, `filme.en.vtt`) e extrai as legendas em texto de dentro dele (SubRip, ASS/SSA, mov_text, WebVTT) pelo `ffmpeg`, numa thread. Legendas em imagem (PGS, DVD) ficam de fora. A fala do instante aparece embaixo, centrada, branca com contorno escuro, e sobe acima dos controles quando eles estão à mostra. Botão CC na cápsula (e tecla C) liga e desliga, voltando à última escolhida; Visualizar → Legendas escolhe qual.
- **Faixas de áudio:** o `ffprobe` passa a listar as faixas de áudio e de legenda com idioma e título (`Track::label`: "Português — Dublado", "Inglês", "Faixa 2"); Visualizar → Faixa de áudio aparece com mais de uma e troca o som na hora (`-map 0:a:N`), sem recomeçar a imagem.
- Testes: unidade (SubRip, WebVTT, arquivos ao lado, Latin-1, faixas do `ffprobe`); cenário com um vídeo de duas faixas de áudio e legenda embutida mais um `.srt` ao lado: a tecla C mostra a legenda de duas linhas acima da cápsula, F põe a janela em tela cheia (barra e dock escondidas); a extração da legenda embutida conferida com o mesmo comando do `ffmpeg`.

## v0.10.77 (2026-11-05): formatos da região (I1)

- Do item I1 faltavam os formatos de número, data, hora e moeda pela região. Antes, o separador decimal vinha da tradução da interface, a hora era sempre de 24 h e o calendário começava sempre no domingo.
- **mide-ui, `kit::region`** (escrito do zero, sem `localeconv`): tabela de regiões (pt_BR, pt_PT, en_US/GB/CA/AU/IN, es_ES/MX/AR, fr_FR/CA, de_DE/CH, it_IT, nl_NL, ja_JP, zh_CN/TW, ko_KR, ru_RU, pl_PL, sv_SE, com reserva pelo idioma) com separadores, ordem da data, relógio de 12/24 h, moeda e primeiro dia da semana. A região vem de `[locale] formats` no mide, senão de `LC_ALL`/`LC_NUMERIC`/`LC_TIME`/`LANG`. O relógio pode ser escolhido à mão (`[locale] clock24`). Funções: `number`, `time`, `date`, `day_month`, `currency`, `time_of`, `date_of`.
- **Onde vale:** tamanhos e "Hoje, 14:05" do Arquivos (mide-ui), Obter Informações ("05/11/2026 às 14:05"), relógio da barra (12 h com AM/PM), calendário da barra (semana começando na segunda em Portugal, na Europa, na China...), relógio grande da tela de bloqueio (12 h sem AM/PM, como no Mac) e as datas das cotações da Calculadora. Os nomes de meses e dias seguem o idioma da interface.
- **Configurações → Idioma e região:** interruptor "Relógio de 24 horas" e uma prévia ("Exemplo: 1.234.567,89 · 05/11/2026 · 14:05 · R$ 1.234,50"). Os formatos valem na hora nos apps do mide; o idioma, no próximo login.
- Fica como está: os números da Calculadora seguem os separadores dela (vírgula decimal), porque o motor de contas usa a vírgula no próprio texto digitado.
- Testes: unidade da região (números, datas, horas, moeda, semana) e do calendário começando na segunda; captura com a região dos EUA (barra "9:10 PM", prévia "1,234,567.89 · 11/5/2026 · 9:10 PM · $1,234.50").

## v0.10.78 (2026-11-05): Arquivos com a barra lateral do Tahoe (B26, parte 1)

- **Barra lateral como a do Finder:** Favoritos com **Recentes** no topo e **Aplicativos** (a pasta de apps do mide, quando existe), Lugares com o Computador, os **discos e pendrives** (com o botão ⏏ de ejetar na linha; desmontado, o clique monta pelo UDisks e entra) e a Lixeira, e a seção **Etiquetas** com as sete cores (bolinhas coloridas).
- **Recentes:** módulo novo `mide::storage::recent`, que lê o `~/.local/share/recently-used.xbel` do freedesktop (o mesmo dos apps GTK, Firefox, LibreOffice) e acrescenta os arquivos abertos pelo Arquivos. Lista os 200 mais novos que ainda existem.
- **Etiquetas:** o mide-ui passa a manter um índice dos itens etiquetados (`~/.local/state/mide/tagged`), atualizado ao ligar ou desligar uma etiqueta; `files::tagged_with(n)` lista os itens de uma cor sem varrer a pasta pessoal (só os que ainda existem e ainda têm a etiqueta).
- **Discos:** o código da área de trabalho foi para a biblioteca (`mide::storage::drives`: montados, removíveis desmontados, montar, ejetar), usado pela área de trabalho e pelo Arquivos.
- Recentes e etiquetas são lugares sem pasta de verdade: criar e colar não valem ali.
- Testes: unidade do XBEL (ler, atualizar, criar); cenário com um arquivo nos Recentes e outro com a etiqueta vermelha: cada lugar lista o seu.

## v0.10.79 (2026-11-05): Arquivos com abas, galeria, agrupar por, renomear vários, busca com filtros e apresentação de slides (B26, partes 2 a 4)

- **Abas como no Finder:** Ctrl+T (e Arquivo → Nova aba) abre uma aba na pasta atual; a barra de abas aparece só com mais de uma, logo abaixo da barra de ferramentas (`ui.tab_bar` do mide-ui), com × e +. Ctrl+W fecha a aba (com uma só, a janela), Ctrl+Tab e Ctrl+Shift+Tab trocam de aba. Cada aba guarda o lugar, o histórico (voltar e avançar), a seleção, a visualização (ícones, lista, colunas), a ordem, o zoom, a busca e as pastas abertas na lista.
- **Abrir em nova aba** no menu de contexto das pastas, ao lado de Abrir em nova janela.
- **Nova janela:** Arquivo → Nova janela (Ctrl+Alt+N; o Ctrl+N continua sendo Nova pasta) abre outra janela na pasta atual.
- **Galeria** (quarto botão da barra de ferramentas e Visualizar → como Galeria): o item escolhido grande, com o nome e a linha "tipo — tamanho — data" embaixo, e a tira de miniaturas para escolher; ← e → andam pela tira, que rola para o escolhido ficar no meio. Lembrada por pasta, como as outras visualizações.
- **Agrupar por** (Visualizar): tipo, data (hoje, ontem, 7 dias, 30 dias, este ano, antes), tamanho (pequenos, médios, grandes) ou etiqueta, com o título de cada grupo na grade de ícones e na lista; dentro do grupo vale a ordem escolhida. Lembrado por pasta.
- **Ordenar por** (Visualizar): nome, data, tamanho ou tipo, também na grade de ícones (antes só pelo cabeçalho da lista).
- **Mostrar as extensões dos nomes** (Visualizar, `[files] extensions`, ligado por padrão): desligado, os nomes aparecem sem a extensão, como o Finder pode fazer.
- A visualização lembrada (`files-view.toml`) ganhou `gallery` e `group`, com valor padrão para os arquivos de versões anteriores.
- **Renomear vários** (Arquivo → Renomear N itens…, Enter ou Ctrl+R com vários escolhidos), como no Finder: substituir texto, adicionar texto (antes ou depois do nome) ou formatar (nome e número, com zeros na frente), sempre mantendo a extensão, com o exemplo do primeiro nome. Confere antes (nome vazio, com barra, repetido ou de um item que já existe) e renomeia em duas passadas por nomes temporários. Ctrl+Z desfaz o lote inteiro.
- **Busca com filtros:** com texto na busca, uma faixa embaixo da barra de ferramentas escolhe onde (a pasta aberta ou a pasta pessoal inteira, numa thread, até 2.000 resultados, sem entrar em links), o tipo (pastas, imagens, documentos, vídeos, áudio, compactados) e a data (hoje, 7 dias, 30 dias, este ano). **Salvar** guarda a busca (`~/.local/state/mide/files-searches.toml`), que aparece na barra lateral em "Buscas salvas" e refaz a busca com os mesmos filtros.
- **Apresentação de slides** (Arquivo → Apresentação de slides, Ctrl+Alt+Y): as imagens escolhidas, ou todas as da pasta a partir da escolhida, em tela cheia sobre preto, trocando a cada 3 s, com o nome e "n de N"; ← → e clique trocam, Espaço pausa, Esc sai.
- **Tamanho do texto** (Visualizar, `[files] text_size`: pequeno, médio, grande, muito grande): só os itens mudam; as barras ficam como estão. Novo no mide-ui: `ui.with_theme`, que ajusta o tema numa área.
- **Barra de ferramentas personalizável** (Visualizar → Barra de ferramentas, `[files] toolbar_hidden`): mostrar ou esconder os botões de visualização, a prévia, a nova pasta e a busca.
- O Obter Informações já tinha comentários editáveis, Abrir com (mudando o padrão do tipo) e permissões editáveis: esse item do checklist estava feito.
- Testes: cenário com Ctrl+T e a aba nova indo para Recentes (barra de abas com "Documentos" e "Recentes"); galeria com a tira andando pelas setas; agrupar por tipo (Pastas, Imagem PNG, Texto); renomear 4 itens trocando "foto" por "img"; apresentação de slides em tela cheia; faixa de filtros da busca; texto muito grande sem o botão de prévia; unidade (renomear vários, visualização lembrada); seções `arquivos`, `vidro`, `programas` e `area-de-trabalho` da bateria, com as coordenadas dos botões de visualização ajustadas ao quarto botão.

## v0.10.80 (2026-11-06): vários cursores (Code e área de texto do mide-ui)

- Do P1/E11 faltavam os vários cursores. Agora estão na área de texto do mide-ui (`TextDoc::extra`), então valem para qualquer app que a use, e o Code ganhou os atalhos do VS Code e do Zed.
- **No documento** (`kit::textarea`, lógica pura com testes): cada edição é aplicada em todos os cursores, de trás para a frente no texto, com os já editados andando junto; cursores que caem no mesmo lugar viram um só; o desfazer volta o lote num passo só. Funções: `each_cursor`, `paste` (com tantas linhas quanto cursores, uma em cada, como no VS Code), `selected_texts` (copiar de todos, um por linha), `toggle_cursor`, `add_next_occurrence`, `add_cursor_vertical` (na coluna do cursor principal), `move_cursors_vertical` e `collapse_cursors`.
- **Na área de texto** (`ui.text_area`): digitar, Enter (com o recuo de cada linha), Tab, Backspace, Delete, as setas, Home e End, copiar, recortar e colar valem para todos; Alt+clique põe ou tira um cursor; um clique comum volta a um só; as seleções e os traços dos cursores extras são desenhados (e entram na chave da imagem guardada do texto).
- **No Code:** Ctrl+D escolhe a palavra do cursor e depois a próxima ocorrência; Ctrl+Alt+↑/↓ põe um cursor na linha de cima ou de baixo; Esc volta a um cursor (quando nenhum painel aberto usa a tecla). Os três também no menu Editar e no menu de contexto.
- Testes: unidade (digitar e apagar em três cursores, desfazer em um passo, próxima ocorrência, copiar e colar uma linha em cada cursor, cursor nas linhas de baixo e de cima); cenários no Code: Ctrl+D três vezes em "let a = a + a;" e "bb" nos três; Ctrl+Alt+↓ duas vezes e "//" nas três linhas; seções `editor` e `calculadora-5` da bateria.

## v0.10.81 (2026-11-06): gravar só uma janela e pastas de captura em inglês (A21, A19, I1)

- **Gravar uma janela** (⌘⇧5 → Janela, e um clique na janela), como no Mac. O compositor acha a janela sob o ponto (`record start janela X Y`) e, a cada quadro, desenha só ela numa textura (a mesma foto da janela que a lâmpada e o fechar usam, `genie::snapshot`), no tamanho do começo da gravação. A janela sai inteira mesmo coberta por outra, e o vídeo acompanha se ela andar pela tela. Fica de fora a barra de título desenhada pelo mide (os apps do mide-ui desenham a própria).
- O painel do ⌘⇧5 ganhou o botão Janela (Tela inteira, Janela, Área) e ficou mais largo (o Gravar cortava na borda).
- **Pastas em inglês (I1):** as capturas vão para Imagens/**Screenshots** e as gravações para Vídeos/**Screen Recordings** (antes "Capturas de tela" e "Gravações de tela", nomes fixos em português). As capturas antigas continuam na pasta de antes.
- Testes: unidade do pedido `janela X Y`; cenário com o ffmpeg de verdade gravando a Calculadora (quadro extraído do vídeo: só a janela, com o número digitado durante a gravação); seção `captura` com o teste novo "gravar só uma janela" e as coordenadas do painel ajustadas.

## v0.10.82 (2026-11-06): widgets da mesa (B27)

- Faltavam os widgets do "Mostrar a mesa". Agora a mesa da tela principal tem widgets como os do macOS Sonoma e Tahoe: cartões de vidro sobre o papel de parede, com cantos de 22 e borda de luz, no tema claro e no escuro.
- **Tipos** (`mide::widgets`, em `src/shell/widgets.rs`): Relógio (ponteiros, o dos segundos na cor de destaque), Calendário largo (dia da semana, o dia grande, o mês com hoje destacado e o primeiro dia da semana da região), Bateria (anel verde, vermelho abaixo de 20% sem carregar), Espaço em disco (anel na cor de destaque com o livre embaixo) e Nota (texto livre, editável no próprio widget, com o título amarelo).
- **Uso:** clique direito no vazio → Adicionar widget › tipo; o widget entra no próximo lugar livre da coluna da esquerda (os ícones ficam à direita). Arrastar muda o lugar (a nota, pela faixa do título); clique direito → Remover widget. Escrever numa nota traz a mesa para a frente enquanto o campo tem o foco, como ao renomear.
- Lugares e textos em `~/.local/state/mide/desktop-widgets.toml`. As mesas dos monitores externos não têm widgets (como os ícones).
- Testes: unidade (lugar livre sem cobrir os outros, gravar e ler o arquivo); cenário na seção `area-de-trabalho` adicionando Espaço em disco e Nota pelo menu, arrastando o widget e escrevendo na nota, conferido no arquivo de estado; capturas com os cinco tipos, o menu e o remover.

## v0.10.83 (2026-11-06): Writer com salvamento automático e legendas numeradas (E2b)

- Revisão do plano do E2b: o Writer já tinha as etapas 1 a 5 quase inteiras (texto formatado, RTF/DOCX/ODT/PDF, impressão, página e ABNT com numeração a partir da página N, cabeçalho e rodapé, estilos, imagens, tabelas, listas com níveis, links, sumário, notas de rodapé, contagem de palavras, régua com tabulações, zoom, ortografia). Faltavam o salvamento automático e a legenda "Figura N".
- **Salvamento automático** (Arquivo → Salvar automaticamente, `[writer] autosave`, ligado por padrão, como no TextEdit): um documento que já tem arquivo é gravado sozinho 3 s depois da última mudança (cada tecla adia). Não grava documento sem nome, com um diálogo aberto ou com uma célula de tabela em edição (gravar tiraria o cursor da célula); espera sair dela. Se a gravação falha (sem permissão, disco cheio), o aviso aparece e o salvamento automático para naquela janela, sem tentar de novo a cada 3 s.
- **Inserir legenda** (Inserir → Inserir legenda, com o cursor numa imagem ou tabela), como a ABNT pede: "Figura N – " embaixo da imagem e "Tabela N – " em cima da tabela, no estilo Legenda (centralizada, letra menor, entrelinha simples), com o cursor no fim para escrever o título. N conta as imagens (ou tabelas) do documento até aquela.
- Ficam para depois do E2b: mesclar células de tabela, linha horizontal, painel de fontes, buscar e substituir com formatação, estilos de parágrafo editáveis e versões do documento.
- Testes: unidade (legenda da segunda figura embaixo dela e da tabela em cima, numeradas); seção nova `writer` da bateria (salvamento automático grava o arquivo; desligado pela configuração, o arquivo fica igual).

## v0.10.84 (2026-11-06): galeria do Arquivos corrigida (pedido do usuário, com fotos)

- **Clicar numa imagem da tira não escolhia (grave):** os quadros da tira usam `ui.background`, que não reserva o ponteiro; o fundo da pasta, desenhado depois, recebia o mesmo clique como clique no vazio e tirava a seleção. Agora o fundo não reage com o ponteiro sobre a tira ou a imagem grande, e a galeria não começa o retângulo de seleção.
- **Seleção da pasta desalinhada:** as pastas e documentos da tira eram ladrilhos (`ui.tile`) 44 pt mais largos que o quadro, deslocados e cobrindo os vizinhos (também tiravam o clique deles). Agora o ícone é desenhado centrado no quadro, e o contorno azul fica em volta dele. A pasta grande perdeu o fundo cinza de "ponteiro em cima".
- **Alinhamento à esquerda:** a tira começava colada na borda (o contorno do escolhido era cortado). Agora tem recuo de 16 pt dos dois lados, fica no meio quando cabe e, quando não cabe, rola para o escolhido ficar no meio.
- **Zoom da imagem:** a página da galeria rolava com a roda (e a imagem crescia junto, porque a altura dela vinha do que sobrava da página). A página não rola mais. A roda sobre a imagem amplia e reduz em torno do ponteiro (100% a 800%), arrastar move a imagem ampliada (até a borda dela), duplo clique alterna entre 100% e 200%, Ctrl +/−/0 também mudam o zoom na galeria, e o zoom aparece nas informações ("— 200%"). A imagem ampliada fica recortada na área e é pedida em resolução maior. Trocar de item volta a 100%.
- Testes: unidade (degraus do zoom); cenários com a roda (200% em torno do ponteiro, reduzir de volta), arrasto e clique na tira; seção `arquivos-visualizacao` com "galeria: clicar numa imagem da tira a escolhe".

## v0.10.85 (2026-11-06): instalador interativo (C3 e C6)

Pedido do usuário: o instalador e o C6 juntos, interativo, com a escolha do sistema
(Slackware, Debian/Ubuntu, Fedora, Arch/Manjaro) e a opção de instalar no sistema e de
remover do sistema.

- `./install.sh` na raiz do projeto. Primeiro menu: instalar (ou atualizar), remover ou
  sair. Depois, a distribuição (a detectada pelo `/etc/os-release` ou pelo
  `/etc/slackware-version` já marcada) e as partes opcionais: apps X11
  (`xwayland-satellite`), tema de ícones do mide, tampa e botão de ligar com o mide e a
  tela de login do mide (greetd, desligada por padrão). Um resumo mostra o que vai ser
  feito e pede a confirmação. Textos em inglês, em português quando o idioma é pt.
- Pacotes: apt, dnf (pulando nomes que não existem) e pacman (filtrando os que o
  repositório conhece); no Slackware, os que faltam do conjunto oficial pelo `slackpkg`,
  e seatd, xdg-desktop-portal-wlr e greetd pelos SlackBuilds do SlackBuilds.org 15.0
  (lista `SLACKBUILDS.TXT`, dependências `REQUIRES` antes, fontes conferidas pelo MD5,
  pacote instalado com o `upgradepkg`; o usuário `greeter` criado como pede o README do
  greetd no SBo).
- Rust: usa o do usuário se for 1.85 ou mais novo; senão, o rustup instala na pasta do
  usuário (sem mexer no sistema nem no `.profile`). A compilação roda sempre como o
  usuário, mesmo com o instalador rodando pelo sudo.
- Os arquivos são montados em `target/install/root` nos caminhos finais (programas, dados,
  fonte, sessão, portais, ativação D-Bus do seletor de arquivos, configuração do portal
  wlr em `/etc/xdg`, PAM da tela de bloqueio, logind/elogind e ícones) e só vão para o
  sistema depois de perguntar. Debian, Fedora e Arch: `/usr/local`, copiado com o tar
  (dono root, sem mexer nas pastas que já existem), com a lista em
  `/var/lib/mide/installed-files`; ao atualizar, o que saiu da versão nova é apagado.
  Slackware: pacote `mide-VERSÃO-ARQ-1_mide.txz` em `/usr`, feito com o `makepkg`.
- Remover: apaga os arquivos da lista (ou `removepkg` no Slackware) e as pastas do mide
  que ficarem vazias, e desfaz a tela de login do mide (volta a de antes). Configurações
  das pessoas e pacotes de dependências ficam.
- `mide-login-install`: com o mide instalado no sistema, não cria mais atalhos em
  `/usr/local/bin` nem copia a sessão, os dados e a fonte (são do instalador), e a remoção
  só apaga os atalhos que apontam para a cópia da tela de login. No Slackware, a tela de
  login sobe pelo `/etc/rc.d/rc.4.local` (o `rc.4` roda ele no lugar de procurar
  GDM/SDDM) e o `/etc/inittab` passa ao runlevel 4; os dois voltam ao que eram com
  `--uninstall`.
- `mide-check` mostra a instalação no sistema (versão e lugar, ou o pacote do Slackware).
- Opções: `--install`, `--remove`, `--distro`, `--yes`, `--dry-run`, `--no-build`,
  `--no-deps`, `--prefix`, `--destdir` e as das partes (`--x11`/`--no-x11` etc.).

## v0.10.86 (2026-11-13): seletor de arquivos no visual do Tahoe

Pedido do usuário (com foto, abrindo uma pasta pelo VS Code): a janela do seletor tinha a
barra de título do compositor, fora do visual das Configurações, e os botões de baixo com
espaços errados até as bordas.

- `mide-chooser` passou a ser janela de conteúdo inteiro (`full_size_content`), um pouco
  maior (760x520).
- No mide-ui, o `FileChooser` ocupando a janela (`embedded`) usa a barra lateral de vidro
  flutuante (`sidebar_panel`, arrastável, com os botões da janela no topo, como as
  Configurações e o Arquivos), a barra de ferramentas sem linha à direita, a lista, e
  embaixo "Nova pasta" à esquerda e Cancelar/principal à direita, com a mesma margem do
  tema dos lados e embaixo. Janela estreita (menos de 560): sem a barra lateral, com os
  botões da janela na barra de ferramentas.
- O diálogo por cima dos apps (Abrir/Salvar do Writer, do Code...) continua igual; as
  partes (barra, lista, linhas de baixo, botões, lugares) viraram métodos usados pelos dois.
- O botão "Nova pasta" ficou do tamanho do texto (antes, 120 fixos).

Atalhos (pedidos do usuário no mesmo dia):

- **Super+L bloqueia também no estilo Mac.** Com o teclado no estilo Mac, a tecla Super
  física é o ⌥ e o `super+l` dos atalhos era lido como ⌘L (que fica com o app), então
  nada bloqueava. Agora a tecla Super física com L bloqueia (como no GNOME e no Windows),
  seguindo o atalho `super+l` das Configurações; o ⌘L continua do app (barra de
  endereço) e o ⌃⌘Q continua bloqueando.
- **Atalhos desenhados nos menus da barra, como no macOS** (`mide::keycaps`): ⌃ ⌥ ⇧ ⌘ na
  ordem do Mac e as teclas ↩ ⎋ ⌫ ⌦ ⇥ ⇞ ⇟ e setas, em vez de "Ctrl+Alt+N". No estilo
  Mac, o Ctrl de um atalho de app é o ⌘ (os apps recebem o ⌘ como Ctrl): "Ctrl+Alt+N"
  aparece "⌥⌘N"; nos atalhos do mide (com Super), o Ctrl é o ⌃ ("⌃⌘F"). No teclado
  comum, Ctrl é ⌃ e a tecla Super é ⌘. Vale para os apps do mide, os GTK, os com
  dbusmenu e o tray.
- Menu do mide: "Bloquear tela" com o atalho (⌃⌘Q no estilo Mac, ⌘L no comum). Menu
  Janela (da barra e o dos apps do mide-ui): Preencher ⌘↑, metades ⌘← e ⌘→, voltar ao
  tamanho anterior ⌘↓.

## v0.10.87 (2026-11-13): ⌘Tab troca de app e ⌥Tab/⌘` passa pelas janelas do app

Pedido do usuário (como já fez no Glove): o ⌘Tab troca entre os apps e o Alt+Tab
alterna entre as janelas do mesmo app.

- **⌘Tab (`super+tab`, `switch_apps`):** como no Mac, um ícone grande por app aberto
  (a janela de cima de cada um), do usado por último para o mais antigo, com as
  minimizadas no fim; o escolhido num quadrado arredondado translúcido e o nome do app
  embaixo. Soltar o ⌘ traz a janela de cima do app. Dois Terminais contam como um app.
- **⌥Tab (`alt+tab`) e ⌘` (`super+grave`, e `super+apostrophe` para a tecla acima do
  Tab no ABNT2), `switch_app_windows`:** só as janelas do app em uso, com as
  miniaturas de antes; com uma janela só do app, nada abre.
- No estilo Mac, o ⌘ é o Alt físico e o ⌥ a tecla Super: Alt+Tab físico troca de app e
  Super+Tab físico passa pelas janelas do app. No teclado comum, Super+Tab troca de app
  e Alt+Tab passa pelas janelas do app.
- O alternador de todas as janelas continua como ação (`switch_windows`), sem atalho
  padrão; as quatro ações novas aparecem em Configurações → Teclado para mudar.
- Ícones dos apps pelo `.desktop` (pelo `app_id` inteiro ou pela última parte), no
  tamanho real da tela, guardados por app e escala.
- **Todas as janelas no alternador** (pedido do usuário no mesmo dia): antes, o painel
  mostrava só as que cabiam numa linha e as outras sumiam. Agora as miniaturas quebram
  em linhas equilibradas (7 viram 4 e 3), a última centralizada, e o painel nunca passa
  de 90% da área útil da tela (sem a barra e a dock); se as linhas não couberem na
  altura, as miniaturas (e os ícones do ⌘Tab) encolhem até um quarto do tamanho.

## v0.10.88 (2026-11-13): galeria do Arquivos com a tira separada e rolável

Pedido do usuário (com foto): faltava separar o item em destaque das miniaturas de baixo,
e a tira precisava rolar para os lados com a roda para chegar aos outros itens.

- A tira fica numa faixa própria, com uma linha em cima e um fundo levemente diferente,
  separada da imagem grande (que continua com o zoom pela roda, o arrasto e o duplo
  clique).
- A roda sobre a tira anda uma miniatura por volta (para baixo = para a direita); a
  barra de rolagem embaixo das miniaturas aparece quando elas não cabem, e clicar ou
  arrastar no trilho leva a tira até ali.
- A tira anda de miniatura em miniatura: as que aparecem ficam sempre inteiras e
  centralizadas (sem um pedaço cortado na borda). Trocar o escolhido pelas setas ou pelo
  clique anda só o necessário para ele ficar à vista; a posição da tira é guardada.

## v0.10.89 (2026-11-13): janelas reorganizadas quando um monitor sai

Pedido do usuário: com um monitor removido, as janelas dele precisam ser remapeadas na
tela que ficou: as maximizadas continuam maximizadas e as soltas maiores que a tela
encolhem para até 90% da área útil e ficam no meio.

- Maximizadas (e as encaixadas numa parte da tela) já iam para a principal no mesmo
  estado; continua assim.
- Soltas: antes iam para o canto de cima, em escada, mesmo maiores que a tela. Agora
  ficam no meio da área útil (sem a barra e a dock), em escada leve de 24 pontos quando
  são várias, e as que não cabem encolhem para até 90% da largura e da altura (com a
  barra de título); janelas de tamanho fixo só mudam de lugar.
- Quando a tela volta, a janela que o mide encolheu volta ao tamanho de antes e à tela
  dela (dentro dela), se ninguém a mexeu.
- Conta em `outputs::fit_free` (testada), aplicada por `State::fit_free_in`.

## v0.10.90 (2026-11-14): desempenho do Arquivos, da mesa e do mide-ui

Pedido do usuário: o mide fica lento com pastas de muitos arquivos, muitas janelas e a
mesa cheia de ícones. Medido antes de mexer (tempo de cada quadro no log de depuração e
um perfil por amostragem, temporário, que não ficou no código), numa pasta de 2.600
itens e numa mesa com 300.

O que custava e o que mudou:
- **mide-ui, formas arredondadas** (o que mais aparece: botões, cápsulas, painéis,
  seleção): passavam pelo rasterizador genérico do tiny-skia, que amostra cada pixel da
  borda 4 vezes. Agora `fill_rounded`, `clear_rounded` e o novo `stroke_rounded`
  calculam a cobertura pela distância à borda, com o miolo de cada linha num trecho só
  (cor opaca preenchida de uma vez). As cápsulas da barra de ferramentas, a barra
  lateral de vidro e a do Arquivos usam o contorno novo.
- **mide-ui, colar imagens** (ícones, miniaturas, textos): `blit_px` direto nos bytes.
- **mide-ui, memória a cada quadro:** a imagem da janela e as das áreas com rolagem
  eram criadas do zero a cada quadro; agora são reaproveitadas. O vidro não apaga mais
  a área antes de pintá-la (a pintura já substitui).
- **mide-ui, grades grandes:** `Ui::tile_hidden`/`Ui::tile_skip` deixam o app pular o
  que não aparece.
- **Arquivos:** a cada quadro copiava a lista inteira de itens (duas vezes), o mapa de
  etiquetas de todos os itens e cada miniatura à vista, e preparava nome e ícone até
  dos itens fora da tela. Agora a lista, as etiquetas e as miniaturas são
  compartilhadas (`Rc`), as etiquetas são indexadas pelos bytes do caminho (o hash de
  um `PathBuf` desmonta o caminho), e a grade pula os itens fora da tela. Ler os discos
  (`lsblk`, a cada 3 s) saiu da linha principal (travava o quadro uns 15 ms).
- **Mesa:** lia as etiquetas de cada ícone do disco a cada quadro (uma chamada ao
  sistema por ícone a cada movimento do ponteiro); agora só com o menu aberto.

Resultado (build de desenvolvimento, otimizado, com a máquina ocupada por outros
programas): Arquivos na pasta de 2.600 itens, de ~20 ms por quadro para ~8,6 ms
(mediana); mesa com 300 ícones, de ~11,3 ms para ~9,5 ms. O compositor com 6 a 12
janelas ficou em ~0,5 ms de processador e de GPU por quadro (com picos de 7 a 14 ms de
GPU quando o desfoque do vidro é refeito); não era o gargalo.

Bateria inteira depois da mudança: as falhas eram de testes que tinham ficado velhos e
de um defeito antigo do Code, nada do desempenho. Corrigidos junto:
- **Code perdia o foco do texto ao abrir:** quando o servidor de linguagem falhava, o
  painel de símbolos sumia e a divisória dele deixava de gastar um número de componente;
  o editor, desenhado depois, mudava de número e o foco ficava num número velho
  (digitar não entrava no texto até um clique). No mide-ui, a divisória (`split`,
  `split_vertical`, `sidebar_panel` e as versões só da divisória) passou a ter a
  identidade pela área que divide, fora do contador.
- Coordenadas da bateria atualizadas: seletor de arquivos no visual do Tahoe (v0.10.86),
  teclado na tela embaixo com a dock escondida (v0.10.40) e janela sem barra de título
  no modo tablet (v0.10.41).

## v0.10.91 (2026-11-16): galeria do Arquivos leve no zoom e no arrasto

Pedidos do usuário depois de instalar a v0.10.90: "dar zoom na imagem pelo finder e
movimentar ela é muito pesado e lento" e "no modo galeria, na parte de baixo, há um
espaçamento que deixa o visual feio".
- **Zoom e arrasto leves:** a imagem grande era reamostrada inteira (filtro bilinear do
  tiny-skia, com uma máscara do tamanho da janela criada a cada quadro) em todo quadro,
  até a cada movimento do ponteiro. Agora o Arquivos guarda o pedaço já ampliado (a
  parte à vista com um quarto de margem de cada lado, `GalleryCache`): arrastar e passar
  o ponteiro só copiam linhas; ampliar de novo só quando o zoom muda ou o arrasto sai da
  margem.
- **Zoom pelo teclado (Ctrl +/−) voltava sozinho:** as teclas eram lidas depois da cópia
  do zoom do quadro, e a cópia antiga voltava no fim. A cópia passou para depois das
  teclas.
- **Zoom em volta do ponteiro e a tira:** usavam o ponteiro nas coordenadas da janela e
  a área nas da página; agora as duas nas da página (`ui.pointer()`).
- **Faixa das miniaturas:** de borda a borda do conteúdo e encostada na barra do
  caminho (a página da galeria não tem mais a margem de 24 pontos em volta; a imagem e
  a tira têm as margens delas).

## v0.10.92 (2026-11-16): arrastar para o Terminal, para a barra lateral do Arquivos e o nome na mesa (M11)

Pedidos do usuário junto do plano do mios:
- **Terminal:** arquivos e pastas soltos na janela viram o caminho completo na linha de
  comando do painel sob o ponteiro, entre aspas simples quando o caminho tem espaço,
  acento ou símbolo (como no Terminal do Mac), separados por espaço e com um espaço no
  fim; a janela (e o terminal de atalho) aceitam arquivos arrastados.
- **Arquivos:** soltar itens sobre um atalho da barra lateral (Favoritos, Computador,
  discos) move para a pasta dele (com Ctrl, copia) e sobre a Lixeira manda para a
  Lixeira; a linha fica na cor de destaque enquanto o arrasto está por cima; arquivos de
  outros apps soltos num atalho são copiados para a pasta dele.
- **Mesa:** em telas com escala (o Chromebook em 150%), o nome do ícone arrastado saía
  deslocado e maior que o ícone: a imagem do arrasto era montada em pontos, mas o nome
  e o selo eram desenhados por funções que já multiplicam pela escala. Agora a imagem
  do arrasto é montada em pixels da tela (mesa, Arquivos e miniatura da captura) e o
  mide-ui a entrega ao compositor no tamanho em pontos (`wp_viewporter`), nítida em
  125, 150 e 200%.

## v0.10.93 (2026-11-16): Monitor de Recursos (M1)

App novo `mide-monitor` ("Resource Monitor"/"Monitor de Recursos"), como o Monitor de
Atividade do Mac, no visual do Tahoe:
- **Abas** (segmentado na barra de ferramentas, Ctrl+1…5): CPU (% CPU, tempo de CPU,
  threads, PID, usuário), Memória (memória residente), Energia (impacto energético pelo
  uso do processador, já que o Linux não mede energia por processo), Disco (bytes lidos
  e escritos, só dos processos do usuário, como no `top`) e Rede (as placas, com
  recebidos, enviados e pacotes: o Linux não dá a rede por processo sem privilégio).
- **Lista** com o nome e o ícone do app instalado (pelo nome do programa), colunas que
  ordenam ao clicar no título, busca (nome, PID ou linha de comando) e Visualizar →
  Todos os processos / Meus processos / Processos ativos.
- **Encerrar** (⊗ ou Visualizar → Encerrar processo): pergunta como o Mac
  (Forçar encerramento / Cancelar / Encerrar; SIGKILL ou SIGTERM). **Obter informações**
  (ⓘ, duplo clique ou Ctrl+I): processo pai, usuário, PID, CPU, memória, threads e a
  linha de comando.
- **Painel de baixo** com os números e o gráfico de cada aba: carga da CPU (sistema em
  vermelho e usuário na cor de destaque, empilhados), pressão da memória do kernel (PSI;
  sem ela, a memória usada), impacto energético com a bateria (carga, alimentação,
  tempo restante, consumo), dados lidos/escritos e recebidos/enviados por segundo.
- **Frequência de atualização** em Visualizar (1, 2 ou 5 s); a leitura roda numa
  thread e acorda a janela.
- Núcleo novo `mide::processes` (`/proc/stat`, `/proc/PID/{stat,status,statm,cmdline,io}`,
  `meminfo`, `pressure/memory`, `diskstats`, `net/dev`), com testes de unidade.
- mide-ui: `Ui::history_graph` (gráfico de histórico, séries empilhadas ou em linha com
  área) e os símbolos `process-stop-symbolic` e `dialog-information-symbolic`.

## v0.10.94 (2026-11-16): temas do boot e papéis de parede do mios (M2)

Com as imagens enviadas pelo usuário (`/home/fabio/Imagens/imagens mide`, 3840x2160):
- **Papéis de parede** em `data/mios/backgrounds` (JPEG 4K, ~400 KB cada): `mios-light`,
  `mios-dark`, `mios-logo-light` e `mios-logo-dark`. O `mide-update` os copia para
  `~/.local/share/mide/backgrounds` e o `install.sh` para `share/mide/backgrounds`; as
  Configurações leem essas pastas (`mide::backdrop::mide_backgrounds_dirs`).
- **Papel de parede automático**, como os do Mac: um par `nome-light`/`nome-dark` vira a
  opção "nome (Automático)" (miniatura dividida na diagonal) e grava
  `[desktop] wallpaper` e `wallpaper_dark`; o compositor usa o escuro na aparência
  escura (`Desktop::wallpaper_path_for`), trocando com o esmaecimento de sempre; a barra
  lê o fundo em uso para a cor do texto (`mide::backdrop::current_wallpaper`). O escuro
  sozinho continua como "nome (Escuro)".
- **GRUB** (`data/mios/grub/mios`): fundo do GRUB com o logo, menu numa caixa de vidro
  escura com cantos arredondados, o escolhido em pílula de vidro claro, fonte Noto Sans
  (convertida para `.pf2` na instalação) e o tempo com a mensagem traduzida pelo próprio
  GRUB. Conferido dando boot num GRUB EFI no QEMU com o OVMF.
- **Plymouth** (`data/mios/plymouth/mios`, tema `script`): o fundo com o logo cobrindo a
  tela, a barra de progresso fina embaixo do logo e o campo de senha (cadeado e um ponto
  por letra) para discos criptografados. Falta ver rodando (no boot da ISO, M4).
- `data/mios/install-boot-theme` (root): instala os dois temas, gera as fontes do GRUB,
  ajusta o `/etc/default/grub` (guardando o de antes) e atualiza o GRUB e o initramfs;
  `--root` para o chroot da ISO, `--no-update` e `--uninstall`.

## v0.10.95 (2026-11-16): Atualização de Software (M6)

App novo `mide-updates` ("Software Update"/"Atualização de Software"), como a Atualização
de Software do Mac, tudo gráfico:
- Ao abrir, atualiza a lista de pacotes e mostra quantas atualizações há, com o nome do
  sistema (o `PRETTY_NAME` do `os-release`: "mios 1.0" no mios) e a hora da última
  verificação; a lista mostra a versão instalada → a nova (as de segurança com selo e
  primeiro), as oito primeiras e "+N outras"; "Mais informações…" abre a lista inteira
  e as notas/changelog de cada pacote.
- "Atualizar agora" instala tudo: o PackageKit pede a senha de administrador pelo polkit
  (a janela do `mide-polkit-agent`) e roda o apt; barra de progresso com a fase
  (esperando a senha, baixando, instalando, terminando). Cancelar a senha volta à lista
  sem erro. No fim, "Reiniciar agora" quando entrou núcleo, firmware, systemd, libc,
  dbus ou o mide.
- "Verificar atualizações automaticamente" (`[updates] auto`, ligado por padrão):
  `mide-updates --background`, iniciado com a sessão (`/etc/xdg/autostart`), procura a
  cada 6 horas e avisa nas notificações.
- Núcleo novo `mide::packages`: cliente do PackageKit no D-Bus do sistema (atualizar a
  lista, atualizações, detalhes, versões instaladas, atualizar, buscar, resolver,
  detalhes, instalar e remover), que a Loja (M7) também vai usar.
- Também: `cmake` na lista de compilação do `install.sh` (o `wasmtime` do Code precisa;
  numa máquina limpa a compilação falhava) e o tema de ícones só avisa se não instalar.

## v0.10.96 (2026-11-16): Loja (M7)

App novo `mide-store` ("Store"/"Loja"), como a App Store do Mac, com os apps da própria
distribuição (o apt do mios), sem catálogo próprio:
- Barra lateral com busca, Descobrir (destaques: GIMP, Inkscape, Krita, Blender,
  LibreOffice, Thunderbird, VLC, OBS e outros que existirem), Criar, Trabalhar, Jogar,
  Desenvolver, Internet, Música e vídeo, Utilitários, Educação e ciência e Instalados;
  grade de ícones com ✓ nos instalados.
- Página do app: ícone, nome, resumo, desenvolvedor, Obter/Abrir/Remover com progresso
  (o PackageKit pede a senha pelo polkit), a primeira captura de tela (baixada para
  `~/.cache/mide/store`), a descrição em parágrafos e versão, instalada, tamanho,
  licença, pacote e site.
- Núcleo novo `mide::appstream`: lê o catálogo AppStream do Debian (DEP-11,
  `/var/lib/swcatalog/yaml/*.yml.gz`) com um leitor próprio do pedaço de YAML que ele
  usa, no idioma da sessão, e os ícones já em cache (o maior tamanho baixado); os
  instalados pelo estado do dpkg.
- Seções com contexto de tradução próprio (`store`): "Play" é "Jogar" aqui.

## v0.10.97 (2026-11-16): ISO do mios pelo CI (M3 e M4)

- **Identidade (M3):** pacote `mios-release` (`packaging/mios-release/build-deb.sh`): o
  `os-release`, o `issue` e o `issue.net` do mios no lugar dos do Debian (desviados com o
  `dpkg-divert`, as atualizações do `base-files` não os trocam de volta), o
  `lsb-release`, `GRUB_DISTRIBUTOR="mios"`, os temas do GRUB (com as fontes `.pf2`) e
  do Plymouth, e a configuração padrão dos usuários novos (papel de parede automático do
  mios). Versão do mios em `iso/VERSION` (1.0).
- **Pacote do mide:** `packaging/debian/build-deb.sh` monta tudo pelo `install.sh`
  (`--prefix /usr --destdir`) e gera o `mide_<versão>_amd64.deb` com as dependências.
- **ISO (M4):** `iso/live` (configuração do live-build do Debian 13: GRUB no BIOS e no
  UEFI com o tema do mios e as entradas "mios", "mios (Português do Brasil)", "mios (safe
  graphics)" e "UEFI Firmware Settings"; lista enxuta de pacotes; o hook com o greetd e
  o greeter do mide, o modo live entrando direto na sessão do usuário `mios`, idiomas
  inglês e português e o nome da máquina), `iso/build.sh` e `iso/ci.sh`.
- **CI:** `.github/workflows/iso.yml` (Actions → mios ISO → Run workflow, e as tags
  `mios-*`) gera os `.deb` e a ISO num contêiner Debian 13 (~20 minutos, com cache do
  cargo e dos pacotes) e guarda a ISO (1,5 GB) e os pacotes como artefatos.
- Correções no caminho: `cmake` para compilar o mide numa máquina limpa,
  `gtk-update-icon-cache` para o tema de ícones, o `user-setup` para o live-config criar
  o usuário do modo live (sem ele, o greetd não achava o usuário) e o greetd depois do
  live-config; o GRUB sem a caixa preta enquanto carrega.

## v0.10.98 (2026-11-16): repositório apt do mios (M5)

Decisão do usuário: o repositório fica nos Releases do próprio `mide` (sem token manual).
- Repositório apt "plano" na release `apt` do GitHub:
  `deb [signed-by=/usr/share/keyrings/mios-archive-keyring.gpg] https://github.com/fabioaacarneiro/mide/releases/download/apt/ ./`
  (os Releases aceitam arquivos de até 2 GB; o pacote do mide tem ~130 MB, acima do
  limite de 100 MB do GitHub Pages).
- Chave de assinatura própria do mios (ed25519, `data/mios/apt/FINGERPRINT`); a
  privada só no segredo `MIOS_APT_GPG_KEY` do Actions; a pública em
  `data/mios/apt/mios-archive-keyring.gpg` e no pacote `mios-release`, que também traz
  `/etc/apt/sources.list.d/mios.sources` (deb822).
- `packaging/apt-publish.sh`: `Packages`, `Release` (Origin/Label mios), `InRelease` e
  `Release.gpg` assinados e, com `--upload`, a publicação na release `apt` (tira os
  `.deb` antigos).
- `.github/workflows/apt.yml`: a cada tag `v*` (ou à mão), gera os pacotes num contêiner
  Debian 13 (`packaging/ci-debs.sh`, o mesmo da ISO) e publica.
- O `mios-release` passa a ter a versão "1.0+<versão do mide>": sobe a cada versão e o
  apt atualiza a identidade, os temas e a fonte junto com o mide. Arquivos dos pacotes
  sem escrita para o grupo (o umask de quem gera não importa mais).

## v0.10.99 (2026-11-16): Discos (M8)

App novo `mide-disks` ("Disks"/"Discos"), como o Utilitário de Disco do Mac:
- Barra lateral com os discos (internos primeiro, depois os removíveis); cabeçalho com
  ícone, nome, tamanho, ligação, dispositivo e tabela de partições (GPT, MBR ou
  nenhuma); barra com as partições em proporção (e os espaços livres), clicável, e a
  legenda em cápsulas.
- Partição escolhida: formato, capacidade, uso (quando montada), onde está montada e o
  dispositivo; Montar/Desmontar, Abrir (no Arquivos), Formatar… (nome e ExFAT, FAT32,
  NTFS, ext4 ou Btrfs) e Apagar partição…; espaço livre: Nova partição… (tamanho, nome e
  formato).
- Disco: Apagar… (tabela GPT ou MBR nova e uma partição), Ejetar e **Pendrive de
  boot…**: Linux (a ISO híbrida gravada no disco inteiro pelo `OpenForRestore` do UDisks,
  inicia em UEFI e em BIOS) e Windows (tabela MBR, partição FAT32, a ISO montada como
  loop e os arquivos copiados, com o `install.wim` maior que 4 GB dividido pelo
  `wimlib-imagex`; inicia em UEFI), com barra de progresso.
- O disco do sistema que está rodando fica protegido (sem apagar nem formatar).
- Núcleo novo `mide::disks`: cliente do UDisks2 (discos e partições pelo
  `GetManagedObjects`, montar, desmontar, formatar, tabela nova, criar e apagar
  partição, rótulo, ejetar/desligar, gravar imagem e montar imagens), que o instalador
  do mios (M9) também vai usar. O polkit pede a senha nas operações de administrador.
- A ISO leva o `wimtools`; o pacote do mide o recomenda.

## v0.10.100 (2026-11-16): Claude no Code (M10)

Painel do Claude no `mide-code`, à direita de tudo (botão de balão na barra, Visualizar →
Claude ou Ctrl+Shift+L; o Ctrl+L continua indo para a linha), com a divisória arrastável:
- Conversa com o Claude Code instalado na máquina (`claude -p` no formato `stream-json`),
  rodando na pasta do projeto aberto. A conversa continua entre mensagens (`--resume`
  com a sessão) e "Nova conversa" começa outra.
- Entra com a conta do Claude, pela assinatura, sem chave de API: "Entrar com o Claude"
  roda `claude auth login --claudeai` (o navegador termina o login) e o painel confere
  sozinho (`claude auth status`) até entrar. Sem o `claude` instalado, mostra o comando
  para instalar.
- Mostra as respostas, cada ferramenta usada (Ler, Escrever, Editar, Rodar, Buscar,
  com o arquivo relativo ao projeto e ✓/✕ no fim) e o modelo.
- Cada ferramenta pede licença no painel (`--permission-prompt-tool stdio`): Negar,
  Permitir ou "Sempre nesta conversa" (aquela ferramenta passa sozinha até a próxima
  conversa). "Parar" interrompe o que o Claude está fazendo.
- Símbolo de conversa novo no mide-ui (`chat-symbolic`).
- Outros agentes ficam para depois: o painel só depende dos eventos do módulo
  `src/bin/mide-code/agent.rs`.

## v0.10.101 (2026-11-16): tela de bloqueio sem gastar processador, e correções do instalador do mios

- Tela de bloqueio: o cursor do campo da senha piscava para sempre e redesenhava a tela
  inteira (em todas as telas) duas vezes por segundo, também com a tela apagada (15–19%
  de um núcleo na sessão do usuário). No mide-ui, o cursor de texto agora para de
  piscar e fica aceso 10 s depois da última tecla ou movimento do ponteiro, como no GTK;
  vale para todos os campos de texto dos apps. O relógio da tela de bloqueio se redesenha
  na virada do minuto (ou a cada 15 s, pela bateria e pelo Wi-Fi), não mais a cada segundo.
- Instalador do mios (M9, em teste): o pacote do mide passa a levar o `mios-installer` e
  o `mios-welcome`; o teclado vai ao `config.toml` do usuário no formato certo
  (`layouts = "br"`; a lista fazia a sessão instalada não abrir).
- Compositor: com um `config.toml` que não dá para ler, o mide abre com os padrões e
  registra o erro (antes não abria, e a pessoa ficava presa na tela de login).
- ISO do CI: os pacotes de um commit levam `+git<commit>` na versão, para o apt não
  trocá-los pelos publicados com o mesmo número.

## v0.10.102 (2026-11-17): o `./install.sh` faz tudo

Pedido do usuário: um script como o do Glove (`glove-setup-tool.sh`), que ajuda quem baixa
o projeto do GitHub e instala tudo, inclusive os temas do GRUB e do Plymouth. O
`./install.sh` já instalava e removia; agora o menu tem também:

- **Atualizar a sessão aberta** (`update`): recompila e troca os programas da sessão do
  mide a partir da pasta do projeto (o `data/mide-update`; dentro da sessão, com `--all`).
- **Só compilar** (`build`): apaga a pasta de debug, os incrementais e as cópias antigas
  do mide e do mide-ui (o cargo guarda uma por versão) e compila em release, mantendo as
  dependências já compiladas.
- **Só as dependências** (`deps`).
- **Tela de login** (`login`, `login remove`).
- **Temas do boot do mios** (`boot-theme`, `boot-theme remove`): GRUB e Plymouth pelo
  `data/mios/install-boot-theme`, que ganhou `--splash` (põe "quiet splash" na linha do
  kernel, sem o que o Plymouth não aparece; a remoção devolve o `/etc/default/grub` de
  antes). Também perguntado na instalação e desfeito na remoção.
- **Pacotes .deb** (`deb`): `mide` e `mios-release` em `target/deb`, com `+git<commit>` na
  versão fora de uma tag (como no CI).
- **ISO do mios** (`iso`): no Debian 13, os pacotes e o live-build do sistema (pede o
  sudo; no fim o chroot da montagem sai e a ISO volta ao usuário); nos outros sistemas,
  o mesmo `iso/ci.sh` do CI num contêiner `debian:trixie` (docker ou podman).
- **Testar a ISO** (`iso-test`, `iso-test bios`, `iso-test disk`): QEMU com KVM, UEFI
  (variáveis próprias) ou BIOS, e um disco virtual de 32 GB para o instalador.

As compilações usam metade dos núcleos, no máximo 4, com `nice -n 19`
(`CARGO_BUILD_JOBS=N` muda): antes o instalador usava todos e travava o computador.

## v0.10.103 (2026-11-17): ISO do mios publicada pelo CI

Pedido do usuário: "ainda não temos iso sendo feitas no ci". O workflow existia, mas só
rodava à mão e guardava a ISO como artefato por 14 dias. Agora:

- A cada versão (tag `v*`), o CI monta a ISO e a publica na release `iso`, trocando o
  arquivo: o endereço de download é sempre o mesmo
  (`releases/download/iso/mios-1.0-amd64.iso`, com o `.sha256` ao lado), e as notas da
  release dizem de qual versão e commit ela saiu.
- As tags `mios-*` (marcos do mios) ganham uma release própria, que fica.
- À mão, a opção "publish" do Run workflow também publica.
- Uma versão nova cancela a montagem da anterior, que já ficou velha.
- Os pacotes da ISO levam sempre `+git<commit>` na versão (também nas tags, e também no
  `./install.sh iso`): o apt publica a mesma versão ao mesmo tempo, e com o número igual a
  montagem parava num "downgrade".
- README com a seção do mios e o link de download.

## v0.10.104 (2026-11-17): bolinha branca no Arquivos

Relato do usuário (com foto): uma bolinha branca solta no meio da área dos ícones do
Arquivos, vista havia tempo. Era o botão do deslizante de zoom da barra de status
(`mini_slider` do mide-ui): a faixa era desenhada na escala da tela e o botão não (em
150% ele caía a 2/3 do lugar, longe do deslizante, que ficava sem botão). O botão agora
usa a mesma escala. No mide-ui também: o símbolo `view-column-symbolic` embutido (fora do
tema do mide, o botão das colunas mostrava a letra "C"). Na Captura, os círculos das cores
passaram a usar a escala da tela (hoje ela roda em escala 1; não muda nada à vista).

## v0.10.105 (2026-11-19): mide pronto pelo apt no Debian e no Ubuntu

Primeira etapa das atualizações sem terminal fora do mios. No Debian e derivados, o
`./install.sh` oferece o pacote pronto do repositório apt do mide como padrão ("as
atualizações chegam pela Atualização de Software"), com compilar aqui como alternativa:
põe a chave e a fonte do repositório, tira antes uma instalação compilada ou de
desenvolvimento (os programas de `/usr/local` viriam antes no PATH), instala o pacote e,
se escolhidos, a tampa e o botão de ligar, a tela de login e os temas do boot. Remover
tira o pacote, a fonte e a chave. O `.deb` passou a pedir a glibc que os binários usam
(hoje 2.39: serve ao Ubuntu 24.04 e ao Debian 13), e o instalador só oferece o pacote
quando o sistema tem essa glibc. O `mide-login-install` reconhece o mide do pacote e copia
os programas instalados para a tela de login. As instalações compiladas guardam as
escolhas em `/var/lib/mide/install-options`, para a atualização pelo app repetir.

## v0.10.106 (2026-11-19): o mide compilado se atualiza pelo app Atualização de Software

Segunda e terceira etapas das atualizações sem terminal (pedido do usuário em
2026-11-19). Para quem tem o mide compilado (Fedora, Arch, Slackware e o PC de
desenvolvimento; no Debian e no Ubuntu o pacote pronto já vem pelo apt):

- **Núcleo `mide::selfupdate`:** descobre como o mide foi instalado (pacote do apt, pelo
  `./install.sh` com as escolhas em `/var/lib/mide/install-options`, pacote do Slackware ou
  a cópia de desenvolvimento da tela de login); a versão mais nova publicada pelas tags
  `vX.Y.Z` do GitHub (`git ls-remote`, sem baixar o projeto); o que mudou desde a versão
  instalada (os títulos dos commits entre as duas tags); e a atualização: numa cópia
  própria do projeto em `~/.cache/mide/source` (clone só com o histórico; os arquivos
  vêm na troca de versão), troca para a tag nova, compila com até 4 núcleos e prioridade
  baixa e instala do mesmo jeito de antes (o `./install.sh` da versão nova com as mesmas
  escolhas, ou o `data/mide-login-install` na cópia de desenvolvimento). A senha é pedida
  na janela do mide (`sudo -A` com o `mide-askpass`; o `root()` do `install.sh` usa o
  `-A` quando não há terminal). A pasta de trabalho de quem desenvolve não é tocada.
- **App Atualização de Software:** um cartão "mide X.Y.Z" com a versão instalada, as
  mudanças (as 6 primeiras, "+N outras mudanças" mostra o resto), o aviso de que compila
  no computador e o botão "Atualizar o mide"; durante, a barra de progresso (baixando,
  compilando N de umas M partes, instalando); no fim, "Reiniciar a sessão agora"; se
  falhar, o fim da saída da compilação e "Tentar de novo". O cabeçalho conta o mide
  como mais uma atualização, e a verificação em segundo plano avisa nas notificações
  (uma vez por versão).

## v0.10.107 (2026-11-19): pacote .deb e ISO voltam a sair do CI

A leitura da glibc mínima (v0.10.105) derrubava o `packaging/debian/build-deb.sh` no CI sem
mensagem: o `objdump` falha nos programas que são scripts (`mide-session`) e, com o
`set -o pipefail`, a falha do `find` encerrava o script. As versões 0.10.105 e 0.10.106 não
chegaram ao repositório apt nem à release `iso` (ficaram na 0.10.104); agora o resultado da
leitura é o que conta, e uma lista vazia para com a mensagem.

## v0.10.108 (2026-11-19): o mide sempre à vista na Atualização de Software

O usuário abriu a Atualização de Software no PC dele e não viu nada sobre o mide. O app
instalado ali era o da 0.10.104 (de antes da atualização pelo código-fonte, que chegou na
0.10.106): uma máquina precisa de uma última atualização à mão até uma versão que já tenha
o recurso. E, mesmo com ele, o mide em dia não aparecia (o cartão só surgia com versão
nova), o que parecia defeito. Agora, onde o mide é compilado na máquina, o cartão "mide
X.Y.Z" fica sempre no mesmo lugar: "Procurando uma versão nova do mide…" durante a
verificação e "O mide está atualizado. As versões novas aparecem aqui quando forem
publicadas." depois. O log diz o tipo de instalação que o app achou (pacote, compilado,
desenvolvimento ou desconhecido) e quando a versão instalada já é a mais nova.

## v0.10.109 (2026-11-19): da instalação de desenvolvimento para o pacote do repositório

O usuário quer as atualizações pelo repositório apt no Debian dele, onde o mide era a
instalação de desenvolvimento (compilada da pasta do projeto e copiada pelo
`data/mide-login-install`). O `./install.sh --install --apt` já tirava essa cópia antes de
instalar o pacote; faltavam três coisas, vistas nesta máquina:

- **Arquivos na pasta pessoal:** o `data/mide-update` deixa o serviço D-Bus do portal do mide
  e a configuração do seletor de tela do portal wlr apontando para
  `target/release` da pasta do projeto, e o tema de ícones na versão daquela compilação
  (com cópias dos ícones dos apps no `hicolor`). Como os da pasta pessoal vêm antes dos do
  sistema, o pacote rodaria o portal e o seletor da pasta do projeto, com ícones velhos.
  Agora a instalação (pacote ou compilada) tira esses arquivos, só os criados pelo
  `data/mide-update` (conferidos pelo conteúdo ou pela marca da versão dos ícones), e avisa
  no resumo. Fontes, papéis de parede e dados dos apps (`~/.local/share/mide`) ficam.
- **Tela de login:** a pergunta "Trocar a tela de login pela do mide?" vinha com "não" como
  padrão; quem já usa a do mide passa a ter "sim" como padrão (antes, com `--yes`, a
  máquina voltava ao LightDM).
- **Compilar depois da troca:** com o pacote instalado, o `./install.sh update` e o
  `data/mide-update` param com a explicação (as versões novas chegam pela Atualização de
  Software; para testar a pasta do projeto, a sessão "mide (desenvolvimento)"; para voltar,
  `./install.sh --remove` e `./install.sh update`). Antes, eles reescreviam os arquivos da
  pasta pessoal apontando para o projeto e copiavam os programas do pacote para a tela de
  login, sem efeito na sessão.

O `install.sh` rodando como usuário passou a usar o `$HOME` dele como pasta pessoal (com
`sudo`, continua a do `SUDO_USER`).

## v0.10.110 (2026-11-19): a troca para o pacote não deixa mais o computador sem tela de login

Na troca da instalação de desenvolvimento pelo pacote (v0.10.109), o `./install.sh` tirava
a tela de login do mide (`mide-login-install --uninstall`) para pô-la de volta no fim. No PC
do usuário, o gerenciador de antes registrado era o LightDM, que já tinha sido
desinstalado: o `--uninstall` desativou o greetd, o `systemctl enable lightdm` falhou e o
script parou. A sessão aberta continuou, mas o computador ficou sem tela de login para o
próximo boot.

- `--uninstall`: só desativa o greetd quando o gerenciador de antes ainda existe
  (`systemctl show -p LoadState`); se não existe, o greetd continua ativo, com a
  configuração de antes, e o aviso diz como ativar outro.
- `./install.sh --install --apt` mantendo a tela de login do mide: nada de tirar e pôr de
  volta; o pacote entra, e no fim o `mide-login-install` passa a usar os programas dele.
- Com o mide instalado no sistema, o greetd abre o `mide --login` do sistema
  (`/usr/bin/mide` no pacote), sem cópia em `/usr/local/lib/mide-login` (onde fica só o
  instalador, para o `--sync` das Configurações): a tela de login se atualiza junto com o
  pacote (antes, a cópia ficaria na versão do dia da instalação). As sobras da cópia de
  desenvolvimento (programas, atalhos em `/usr/local/bin`, `mide-session` e dados em
  `/usr/local/share/mide`) saem nessa hora.
- Configurações → Usuários e grupos: a tela de login conta como instalada pelo instalador na
  pasta dela (`/usr/local/lib/mide-login/mide-login-install`), não mais pela cópia do
  `mide-login` (que não existe com o mide do sistema): o botão "Aplicar à tela de início de
  sessão…" continua aparecendo.

## Correção: switches, sliders e tema não funcionavam no mide-settings

### Causa raiz (comprovada)

O `split_view` da seção Aparência do `mide-settings` iniciava o arrasto do divisor apenas
quando o clique era completado (`clicked` = apertar + soltar), em vez de iniciar ao
pressionar (`pressed`). Como consequência, ao clicar num switch/slider dentro de um
painel do `split_view`, o estado visual podia não ser aplicado com estabilidade entre
frames, e o valor lido de volta (via `effect_on()`/`flag()` no `config.toml`) não
coincidia com o que o usuário havia escolhido, causando oscilação aparente dos
interruptores e falha ao aplicar tema (Claro/Escuro, cor de destaque, vidro).

### Correções aplicadas

**mide-ui (`src/kit/ui.rs`):**
- `split_view`: o divisor inicia o arrasto em `pressed` (ao pressionar o botão sobre o
  divisor), não apenas em `clicked`. Assim o usuário pode pegar o divisor e mover sem
  soltar o botão, e o layout dos painéis fica estável.
- Testes unitários novos: `switch_clique_altera_e_mantem_valor`,
  `switch_detail_clique_altera_e_mantem_valor`, `slider_arrasto_altera_e_mantem_valor`,
  `split_view_divisor_altera_tamanhos`, `split_view_primeiro_painel_recebe_largura_correta`,
  `split_view_arrastar_divisor_move_limite` e
  `split_view_com_dropdown_e_switch_mantem_estado` (integração: dropdown + switch dentro
  de `split_view`, como na seção Aparência do `mide-settings`).

**mide (`mide-ui` submódulo atualizado para `b1364f9`):**
- Submódulo `mide-ui` apontando para a branch `feat/tahoe-integration-supervision` do
  repositório `darkstarfire/mide-ui`, commit `b1364f9`.

**Testes executados:**
- `cargo test --lib` no `mide-ui`: 150 aprovados, 0 falhas.
- `cargo test --bin mide`: 117 aprovados, 0 falhas.
- `cargo check --workspace`: aprovado (apenas warnings pré-existentes).
- `cargo clippy --all-targets`: aprovado (apenas warnings pré-existentes).
- Build release: `cargo build --release --workspace` concluído.

**Pacote Slackware:**
- `/tmp/mide-0.10.110-x86_64-1_SBo.txz` gerado com `USE_PREBUILT=1 fakeroot
  ./packaging/slackware/mide.SlackBuild`.
- Instalar com `installpkg` ou `upgradepkg` no Slackware.

**Commits enviados:**
- `darkstarfire/mide-ui`: `b1364f9` (branch `feat/tahoe-integration-supervision`).
- `darkstarfire/mide`: `76d65ee` (branch `fix/switch-oscillation-theme-sync`, submódulo
  atualizado para `b1364f9`).
