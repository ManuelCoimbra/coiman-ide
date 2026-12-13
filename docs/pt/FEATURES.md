<!--
Secções do docs/FEATURES.md em português de Portugal, para o site (site/make.py). O que não está
aqui aparece em inglês. Cada secção começa por um comentário com o título em inglês e a marca do
texto inglês de que foi traduzida: se o inglês mudar, `python site/make.py` avisa, e diz a marca nova.
Os nomes de botões e comandos são os da interface (crates/coiman-core/locales/pt-PT.toml); os
painéis das extensões ainda estão em inglês.
-->

<!-- en: (top) | ec39db168c2b -->
# Funcionalidades

Tudo o que o Coiman IDE faz, área a área. O [README](../README.md) explica como o compilar.

| Área | O que tem |
| --- | --- |
| [Começar](#getting-started) | [Instalar e atualizar](#installing-and-updating), [Primeiros passos](#first-steps), [A janela](#the-window), [Packs](#packs), [Confiança na área de trabalho](#workspace-trust), [Definições, atalhos e temas](#settings-keybindings-and-themes), [Línguas da interface](#interface-languages) |
| [Ficheiros e pastas](#files-and-folders) | [Explorador](#explorer), [Gestor de ficheiros](#file-manager), [Abertos recentemente](#recently-opened), [Guardar e recarregar](#saving-and-reloading), [Anular e trabalho interrompido](#undo-and-interrupted-work), [Local history](#local-history), [Project snapshots](#project-snapshots), [Workspaces with more than one folder](#workspaces-with-more-than-one-folder) |
| [O editor](#the-editor) | [Escrever código](#writing-code), [Encontrar coisas](#finding-things), [Cores de sintaxe e guias](#syntax-colors-and-guides), [Code structure](#code-structure), [Indentation](#indentation), [Tags and quotes](#tags-and-quotes), [Colors](#colors), [Fonts](#fonts), [Snippets e macros](#snippets-and-macros), [Pré-visualização de Markdown](#markdown-preview), [VS Code editor actions](#vs-code-editor-actions), [Vim and Helix modes](#vim-and-helix-modes) |
| [Linguagens de programação](#programming-languages) | [Language servers](#language-servers), [Without a language server](#without-a-language-server), [Code generation and NULL checks](#code-generation-and-null-checks), [C and C++](#c-and-c), [Maven](#maven), [Converter código](#converting-code), [Scripts e ficheiros de configuração](#scripts-and-settings-files) |
| [Executar, depurar e testar](#run-debug-and-test) | [Executar um programa](#run-program), [Terminal](#terminal), [Depuração](#debugging-codelldb), [Executar, testar e verificar](#run-test-and-check-cargo), [Testing extras](#testing-extras), [Run history](#run-history), [Profiling](#profiling), [Benchmarks](#benchmarks) |
| [Git e revisão](#git-and-review) | [Controlo de código](#source-control-git), [Code review](#code-review) |
| [Perceber um projeto](#understanding-a-project) | [Architecture](#architecture), [Code health](#code-health), [Project status](#project-status), [Project metadata](#project-metadata), [Project docs](#project-docs), [API docs](#api-docs), [Build insights](#build-insights) |
| [Web, dados e dispositivos](#web-data-and-devices) | [HTTP client](#http-client), [OpenAPI](#openapi), [Web extras](#web-extras), [Databases](#databases-sqlite-postgresql-mysql-sql-server-redis-mongodb), [Data viewers](#data-viewers), [Infrastructure files](#infrastructure-files), [Shaders](#shaders), [Serial monitor](#serial-monitor), [Binary size](#binary-size) |
| [Agentes e extensões](#agents-and-extensions) | [Agents](#agents-opencode), [Plugins](#plugins-webassembly) |

<!-- en: Getting started | af9032a03f29 -->
## Começar

Instalar, orientar-se, e pôr o Coiman ao seu gosto.

<!-- en: Installing and updating | 5e4309b5894a -->
### Instalar e atualizar

O Coiman nunca se atualiza sozinho e não abre nenhuma ligação para procurar atualizações. Cada forma de
o instalar tem o seu próprio atualizador, fora do programa, usado quando o pede (`docs/PUBLISHING.md`
explica como uma versão chega a cada uma):

- **Programa de instalação do Windows**: instala para um utilizador ou para todos, com uma entrada no
  menu Iniciar e outra na lista de aplicações. O instalador de uma versão mais nova substitui a antiga
  no mesmo lugar e retira as extensões que ela já não traz; se o Coiman estiver aberto, pede primeiro
  para o fechar.
- **Scoop**: instalado a partir do endereço do `coiman-ide.json` da versão publicada, que dá sempre a
  mais nova, por isso `scoop update coiman-ide` encontra-a.
- **AppImage**: o AppImageUpdate descarrega só as partes que mudaram, com o ficheiro `.zsync` que está
  ao lado da AppImage de cada versão.
- **Repositório APT e RPM**: assinado, no GitHub Pages; `apt upgrade`, `dnf upgrade` ou `zypper update`
  trazem cada versão nova (`docs/INSTALL-LINUX.md`).
- **Mais tarde**: winget (à espera da primeira revisão), a Snap Store e o AUR. O processo de publicação
  já os inclui; cada um começa quando a sua conta e o seu segredo estiverem prontos
  (`docs/PUBLISHING.md`). O Coiman não está no Flathub (ver `docs/PUBLISHING.md`).
- **Zip, tar.gz e os ficheiros de pacote**: instale o ficheiro mais novo da mesma forma.

As definições ficam em `%APPDATA%\coiman-ide` ou `~/.config/coiman-ide` em todas as atualizações e
desinstalações.

<!-- en: First steps | de45c83bd77a -->
### Primeiros passos

- **Ajuda: Fazer a visita guiada** mostra onde estão as coisas, uma parte da janela de cada vez, com
  um botão para experimentar cada uma: projetos, o editor, procurar e comandos, executar e depurar,
  o terminal, as ferramentas das linguagens, o Git, as definições e as extensões.
  - A página de boas-vindas oferece-a até ser feita.
  - O projeto de exemplo, no menu Ajuda, cria um pequeno projeto em Python, C, Java, JavaScript ou
    Rust e abre-o, pronto a executar com Ctrl+Shift+F10.

<!-- en: The window | 534e8a76dd2f -->
### A janela

- Barra de título integrada, como no VS Code: os menus, o título da janela e os botões da janela partilham
  uma barra. Arraste-a para mover a janela, clique duas vezes para maximizar, redimensione por qualquer lado.
- **Procurar na barra do topo**: a caixa do meio abre Procurar em tudo (ou carregue duas vezes em Shift). `workbench.search_in_top_bar = false` põe em vez dela uma lupa à direita. É o único botão de procurar: a dock não tem nenhum.
- **Mudar o painel e a barra lateral de lugar**: o botão ≡ no cabeçalho do painel põe-no em baixo, à
  direita ou numa janela própria por cima do editor.
  - Arraste essa janela pelo cabeçalho até à margem de baixo ou da direita do editor e ela volta a
    encaixar.
  - O mesmo menu muda a barra lateral para o outro lado do editor (na disposição Ilhas, arraste o
    ícone de uma ferramenta para a outra barra).
  - Os lugares, os tamanhos e uma barra lateral fixada ficam guardados com o projeto. **View: Reset
    Layout** repõe tudo como no início.
- Ampliar a janela inteira, texto, ícones e painéis (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`, `Ctrl`+roda,
  beliscar), guardado como `workbench.zoom`, de 50% a 300%, 125% de origem.
  - `Ctrl`+roda ou beliscar sobre o código ou o terminal amplia só essa parte (`editor.font_size`,
    `terminal.font_size`), e `Ctrl+Shift+=`, `Ctrl+Shift+-`, `Ctrl+Shift+0` ampliam o código.
  - A lupa na barra de estado tem botões para cada um; mostrar ou ocultar a barra lateral (`Ctrl+B`)
- **Tamanhos para toque** (`workbench.touch`): botões, linhas e barras de deslocamento maiores, para os dedos. Desligado, a não ser que o ligue; em automático, liga-se no Android.
- **Imagens por segundo**: nada é desenhado enquanto nada muda. Quando algo muda, o ritmo é o do ecrã em que a janela está; `workbench.max_fps` põe um limite mais baixo para poupar energia (0 segue o ecrã).

<!-- en: Workspace trust | 951640c81135 -->
### Confiança na área de trabalho

Abrir uma pasta não executa nada dela. Até clicar em **Confiar na pasta**, fica em Modo restrito: pode
ler e editar ficheiros, mas o `.coiman/settings.toml` dela é ignorado, e os servidores de linguagem, o
Git, o Cargo, as configurações de execução, o Executar e a depuração estão desligados. A confiança
abrange as subpastas e é lembrada fora do projeto. **Áreas de trabalho: Confiar ou restringir esta
pasta** deixa-o mudar de ideias mais tarde. O terminal integrado é a sua própria shell e continua
disponível.

**O que uma pasta pode executar**: **Ver o que pode executar**, ao lado da pergunta sobre a confiança,
ou **Áreas de trabalho: Mostrar o que esta pasta pode executar**, lista o que a pasta traz que pode
executar programas: hooks e definições do Git (um `core.fsmonitor`, um filtro, um alias), `build.rs` e
macros procedimentais, scripts de instalação de pacotes, `setup.py`, ficheiros do Gradle e do CMake,
tarefas que correm ao abrir, `.envrc`, comandos de contentores, e hooks, servidores e instruções de
agentes, cada um com o ficheiro e a linha (um clique abre-os). Só lê, como texto: não segue ligações nem
um `.git` que aponte para outro lado, escreve por extenso os caracteres que não se veem, e não olha para
dentro dos pacotes instalados nem das pastas de compilação. Pode escapar-lhe o que um programa esconda
num ficheiro próprio.

<!-- en: Settings, keybindings and themes | 6fe4fe402df9 -->
### Definições, atalhos e temas

- **Definições** (`Ctrl+,`): TOML, em camadas: as de origem → as do utilizador
  (`<config>\settings.toml`) → as da área de trabalho (`<folder>/.coiman/settings.toml`)
  → as suas para essa pasta (`<config>\projects\…\settings.toml`).
  - **Utilizador**, **Esta pasta** e **Esta pasta, só para mim**, nas Definições, escolhem quais mudar. As
    últimas ficam no seu computador, nunca no projeto, por isso mais ninguém as recebe; passam por cima das
    da pasta e também valem no Modo restrito. **Preferências: Abrir as minhas definições para esta pasta**
    abre-as. Dependem do lugar da pasta: se a mudar de sítio, começam de novo.
  - Os ficheiros podem ter `extends = "other.toml"` e tabelas `[windows]` / `[macos]` / `[linux]`.
  - As chaves desconhecidas e os erros aparecem na barra de estado; guardar um ficheiro de
    definições aplica-o.
  - `editor.font_size` e `workbench.ui_font_size` são separados, e somam-se a `workbench.zoom`.
- **Atalhos** (`Ctrl+K Ctrl+S`): `<config>\keybindings.toml` com os nomes de comando do VS Code,
  combinações de duas teclas seguidas, `when = "editorTextFocus"`, e `-command` para retirar um de
  origem.
  - Os menus e a paleta mostram os atalhos ativos.
  - **O rato também**: `key = "ctrl+middleclick"` executa um comando com um clique. `click`, `middleclick`,
    `rightclick`, `mouseback`, `mouseforward`, `wheelup` e `wheeldown`, com Ctrl, Shift ou Alt; o botão do
    meio e os laterais também funcionam sozinhos. **Alterar**, em Atalhos de teclado, tem uma caixa onde clicar.
    - No código, um clique põe primeiro o cursor onde cai, a não ser dentro de uma seleção, por isso Ir
      para definição vai ao que foi clicado. O comando mantém as teclas, e esse clique deixa de fazer o que
      fazia. Os cliques em menus e caixas de diálogo ficam como estão.
  - O `<folder>/.coiman/keybindings.toml` de um projeto, na mesma forma, passa por cima do seu: os
    atalhos dele ganham, e as entradas `-command` dele retiram os seus ou os de origem.
  - Guardá-lo aplica-o.
- **Variáveis de ambiente** (`[env]` nas definições): `RUST_LOG = "debug"` e semelhantes, para
  terminais, Executar e tarefas.
  - O `.coiman/settings.toml` de um projeto acrescenta às suas e passa por cima delas; `${NAME}` é
    uma variável tal como o Coiman a recebeu ao arrancar (`PATH = "${PATH};C:/tools"`).
  - Em Modo restrito só as suas valem, por isso uma pasta sem confiança não pode definir o que uma
    shell executa ao começar.
  - Definições > Terminal > **Variáveis de ambiente** edita-as: cada variável com o seu valor, ×
    para retirar uma, e uma linha para acrescentar; com **Esta pasta** escolhida, são as do projeto.
- **Claro ou escuro como o computador**: sem tema escolhido, o Coiman arranca em Coiman Light, ou em
  Coiman Dark quando o computador está em modo escuro (o modo das aplicações do Windows, o macOS, e
  no Linux o sistema de janelas, senão o estilo do GNOME, o tema do GTK ou o esquema de cores do
  KDE; `GTK_THEME` também), e acompanha uma mudança enquanto está aberto.
  - O Coiman Light é o azul do ícone sobre branco, com as cores de código do Light Modern.
  - Seguir o sistema, a primeira opção do seletor de temas, volta a isto depois de escolher um tema;
    um tema escolhido à mão ou pelo horário ganha sempre.
  - As definições anteriores a isto mantiveram o Coiman Dark que tinham. `COIMAN_SYSTEM_THEME=light`
    ou `dark` faz as vezes do modo do computador, para experimentar.
- Tema **Olive Console**: painéis verde-azeitona, texto caqui e um destaque mostarda, como eram os
  menus de jogos e as consolas de programação no início dos anos 2000.
  - Os botões, janelas e menus têm arestas em relevo, claras em cima e à esquerda e escuras em baixo
    e à direita.
  - Os campos de texto e os botões carregados são rebaixados, e as linhas de separação são gravadas.
    Os cantos são retos e as janelas não têm sombra.
  - Os cartões, painéis e dock do próprio Coiman também são retos e em relevo.
- Temas **Green Terminal** e **Amber Terminal**: a única cor de um ecrã de fósforo, em vários tons
  sobre preto.
  - O código distingue-se pelo brilho, com os comentários mais apagados e em itálico, e o vermelho
    fica para os erros.
  - O estilo Terminal deles escreve tudo no tipo de letra do código, desenha contornos retos que
    acendem sob o ponteiro, dá ao texto um halo ténue e passa linhas ténues pela janela.
- **Estilo** (`workbench.style`, nas Definições): **Do tema** (o de origem: o Olive Console em relevo, os temas
  Terminal no estilo Terminal, os outros planos), **Plano**, **Em relevo** ou **Terminal** para todos os temas,
  nas cores de cada um.
- **Botões da janela** (`workbench.window_buttons`, nas Definições): minimizar, maximizar e fechar
  **Do estilo** (planos; caixas em relevo no estilo em relevo; `[_] [#] [X]` no estilo Terminal), ou
  sempre **Plano**, **Pontos** (três pontos de cor, com marcas ao passar por cima), **Círculos**,
  **Caixas** ou **Parênteses retos**.
  - **Lado dos botões da janela** põe-nos à direita ou à esquerda da barra do topo (fechar primeiro,
    à esquerda).
  - **Botão de fechar vermelho** desligado dá ao fechar e aos pontos as cores do tema.
- **Separadores** (`workbench.tab_style`): os do editor **Da disposição**, ou sempre **Etiquetas**,
  **Sublinhado** (uma linha por baixo do que está aberto), **Quadrados** (em caixa, com uma linha em cima) ou
  **Inclinados** (como os de uma pasta de arquivo).
- **Quando os separadores não cabem** (`workbench.tabs_fit`): **Deslocar** (a roda do rato move a barra),
  **Separadores mais estreitos** (os nomes longos são cortados, e aparecem inteiros sob o ponteiro; os muito
  estreitos fecham com um clique do botão do meio) ou **Mais linhas** (quatro à vista, o resto ao deslocar). O
  separador que está à frente fica sempre à vista e, enquanto houver escondidos, um botão no fim da barra
  mostra a lista de todos.
- **Barras de deslocamento** (`workbench.scrollbars`): **Predefinido** (sobre o conteúdo, à vista ao deslizar ou
  sob o ponteiro), **Finas** e **Largas** (sempre à vista), ou **Ocultas** (deslizar continua a funcionar).
- **Densidade** (`workbench.density`): **Compacta**, **Normal** ou **Espaçosa**, o espaço à volta de linhas,
  botões e listas, incluindo as linhas do Explorador.
- **Daltonismo** (`workbench.color_vision`): **O vermelho e o verde parecem iguais** (`red_green`) ou
  **O azul e o amarelo parecem iguais** (`blue_yellow`) mostra erros, sucessos, avisos, resultados de testes
  e linhas acrescentadas, alteradas e removidas em cores que se distinguem, em temas escuros e claros. O
  vermelho, o verde e o amarelo do terminal seguem a escolha, tal como as cores de estado que as extensões
  usam. As cores que um tema dá ao código ficam como estão.
- **Menos movimento** (`workbench.reduced_motion`): painéis, separadores, janelas e o deslocamento mudam de
  imediato, e o que está à espera mostra três pontos parados em vez de um anel a rodar. Também fica ligado
  quando o sistema pede menos movimento: **Efeitos de animação** desligados no Windows, **Reduzir movimento**
  no Mac ou **Animação reduzida** no GNOME.
- **Espaço entre letras e linhas** (Definições > Editor): `editor.letter_spacing` acrescenta 0 a 6 pontos a
  seguir a cada carácter do código, `editor.line_spacing` faz as linhas 1 a 3 vezes mais altas do que a
  letra. As letras ligadas (árabe) continuam ligadas, e as ligaduras ficam desligadas com letras espaçadas.
- **Cursor de texto** (Definições > Editor): **Forma do cursor** **Linha**, **Bloco** ou **Sublinhado**
  (`editor.cursor_style`); **Cursor a piscar** (`editor.cursor_blink`, desligado de origem: fica fixo enquanto
  escreve e pisca depois de uma pausa); **Largura do cursor**, de 1 a 6 (`editor.cursor_width`). O Vim e o Helix
  mantêm o seu bloco no modo normal.
- **Temas de cores** (`Ctrl+K Ctrl+T`): qualquer tema do VS Code.
  - No seletor, um tema em que o ponteiro pare um segundo é mostrado sem ser escolhido; sair traz de
    volta o escolhido.
  - O seletor lista os temas do VS Code instalado (os que traz e `~/.vscode/extensions`) e de
    `<config>\themes`; `workbench.color_theme` aceita também o caminho de um tema `.json`.
  - Os ficheiros de tema podem ter comentários e `include`; as cores dos elementos valem para as
    cores por tree-sitter e por syntect.
- **A página de boas-vindas cumprimenta-o pelo nome** ("Boa tarde, Manuel."): o de `workbench.greeting_name`, senão
  a primeira palavra do `user.name` do Git, senão o nome da conta; `-` para nenhum nome.
- **O logótipo acompanha o tema**: o ícone do Coiman na página de boas-vindas, na dock e como ícone
  da janela (barra de tarefas, Alt+Tab) leva a cor de destaque do tema, e o hexágono um tom escuro
  dela.
  - O destaque é a primeira das cores de contorno do foco, contorno ativo, botão e ligação do tema
    que sobressaia do fundo. O Wayland mantém o ícone do lançador: aí uma janela não o pode mudar.
  - No Windows, a janela tem o identificador de aplicação do Coiman e o ícone com o destaque para
    voltar a abrir, por isso a barra de tarefas do Windows 11 também o mostra, e um ícone afixado a
    partir da janela aberta mantém-no.
  - Os atalhos do instalador partilham o identificador, por isso um afixado e a janela aberta são um
    só botão.
  - Os atalhos para o mesmo programa afixados na barra de tarefas ou postos à mão no menu Iniciar
    também recebem o identificador, quando o Coiman arranca ou o tema muda; os atalhos para outros
    programas, ou para outra cópia do Coiman, ficam como estão.
  - Recebem também o ícone com o destaque, de uma cópia (`coiman-icon-*.ico`) ao lado do programa: a
    barra de tarefas do Windows 11 desenha em branco um botão afixado cujo ícone esteja na pasta de
    configuração.
  - Onde não se pode escrever na pasta do programa (uma instalação para todos os utilizadores),
    mantêm o ícone do programa; um ícone que alguém tenha escolhido para o atalho fica.
  - Um destaque novo aparece logo no botão afixado.
- **Ligaduras** (`editor.font_ligatures`, ligadas): com um tipo de letra de código que as tenha
  (Fira Code, JetBrains Mono, Cascadia Code, definido em `editor.font_family`), `->`, `=>`, `!=`,
  `>=`, `===`, `<!--` e as restantes são desenhadas como o tipo de letra as junta.
  - Cada carácter mantém a sua célula, por isso o cursor e as seleções passam por eles um a um.
    Desligadas, cada carácter é desenhado por si.
  - `editor.font_ligatures_off = ["==", "!="]` deixa essas de fora (uma mais comprida que as tenha,
    `===` ou `!==`, sai também, para não ser desenhada meia ligadura).
- **Coiman High Contrast** e **Coiman High Contrast Light**: branco sobre preto e preto sobre branco, contornos
  vivos, e cores de sintaxe escolhidas para se lerem bem.
- **Temas incluídos**: Catppuccin (Mocha, Macchiato, Frappé, Latte), Dracula (e Soft), GitHub (nove), Gruvbox
  (seis), Nord, One Dark Pro (cinco) e Tokyo Night (Night, Storm, Light), tirados sem alterações das suas extensões
  com licença MIT (`data/themes/LICENSES.md`).
- **Packs de ícones de ficheiros** (**Preferências: Ícones dos ficheiros**, `workbench.icon_theme`):
  Material Icon Theme (o de origem), Catppuccin e vscode-icons, todos MIT.
  - O Catppuccin acompanha o tema de cores Catppuccin em uso (Mocha, Macchiato, Frappé; Latte nos
    temas claros): as variantes são os mesmos ícones noutras cores, por isso o Coiman guarda um
    conjunto e troca as cores.
  - Um tema de ícones do VS Code cujos ícones sejam ficheiros SVG ou imagens (PNG e semelhantes)
    pode ser acrescentado do Open VSX ou com **Importar do VS Code**, e os instalados no VS Code
    aparecem na lista como estão ("(VS Code)"), lidos da pasta de extensões dele.
  - Os ícones em `currentColor` levam a cor do texto do tema, como no VS Code; os temas desenhados
    com um tipo de letra (Seti) não podem ser usados.
  - As pastas também levam os ícones do pack, no Explorador e no Gestor de ficheiros: por nome
    (`src`, `test`, `docs`), abertas ou fechadas, e a pasta do próprio projeto.
  - Um pack sem ícones de pastas mantém o contorno do Coiman, na cor do que a pasta tem dentro, com
    as cores do tema (código na de destaque, testes no verde, o que é gerado na cor dos ficheiros
    alterados); um pack acrescentado do Open VSX antes de haver ícones de pastas recebe-os quando
    for acrescentado outra vez.
- **Temas do Open VSX** (**Preferências: Obter temas do Open VSX**, ou Definições > Mais temas): procure em
  open-vsx.org temas de cores e de ícones e instale-os; **Usar** aplica um logo. É o `curl` que os obtém, por isso o
  programa não abre ligações; só ficam os temas da extensão, nunca o código, os snippets ou as linguagens dela (ver
  PRIVACY.md).

<!-- en: Interface languages | 1d979026ba29 -->
### Línguas da interface

- **Línguas da interface**: inglês, francês, português (de Portugal e do Brasil), espanhol, chinês
  simplificado, alemão, italiano, neerlandês, polaco, checo, ucraniano, sueco, turco, indonésio,
  japonês, coreano, russo, hindi, hebraico, árabe (egípcio, marroquino e levantino) e urdu (as
  últimas dezoito ainda não foram lidas por falantes nativos).
  - Da primeira vez usa a língua do computador (no Windows a língua de apresentação do utilizador,
    no macOS a primeira língua preferida, nos outros `LANG`); **Definições > Aspeto > Língua**
    (`workbench.language`) muda-a logo.
  - A Paleta de comandos encontra um comando pelo nome em qualquer das duas línguas. O texto por
    traduzir aparece em inglês. As escritas que não são a latina usam os tipos de letra do sistema.
- **Da direita para a esquerda**: **Definições > Aspeto > Direção**
  (`workbench.interface_direction`) espelha a janela, com a barra de atividades, a barra lateral e
  os painéis laterais à direita.
  - Automática fá-lo nas línguas que se escrevem da direita.
  - Os menus, os menus do botão direito, as janelas, os painéis, as Definições e a página de
    boas-vindas acompanham; o código, as diferenças e o terminal ficam da esquerda para a direita.
  - Uma pré-visualização de Markdown segue a direção do próprio texto (ver RIGHT-TO-LEFT.md). Ver
    [TRANSLATING.md](TRANSLATING.md).

<!-- en: Files and folders | b9123a92ac45 -->
## Ficheiros e pastas

Abrir, mover e guardar ficheiros, e recuperar o que tinha.

<!-- en: Explorer | ead563033294 -->
### Explorador

- Explorador de ficheiros (árvore de pastas lida à medida que se abre), separadores com marca de texto por
  guardar, caminho do ficheiro, ícones por tipo, e criar, mudar o nome e eliminar no Explorador (botão
  direito; eliminar manda para a Reciclagem). **Novo...** cria ficheiros e pastas na pasta selecionada, ou ao
  lado do ficheiro selecionado.
- O Explorador funciona com o teclado, com as teclas do VS Code.
  - Um clique seleciona uma linha e abre um ficheiro, e o teclado fica no Explorador; Ctrl+clique e
    Shift+clique escolhem mais linhas; um duplo clique ou **Enter** leva o ficheiro para o editor, e
    **Espaço** abre-o e fica.
  - As setas movem, Esquerda e Direita fecham e abrem pastas ou sobem e entram, Home, End e as
    teclas de página saltam, e escrever um nome salta para ele.
  - **F2** muda o nome, **Delete** manda as linhas selecionadas para a Reciclagem e **Shift+Delete**
    elimina-as definitivamente, sempre depois de perguntar (Enter confirma, Escape cancela).
  - **Ctrl+C**, **Ctrl+X** e **Ctrl+V** copiam, cortam e colam ficheiros e pastas ("a copy.txt"
    quando o nome está ocupado; os ficheiros abertos acompanham uma mudança de lugar),
    **Shift+Alt+C** copia caminhos, **Ctrl+A** seleciona tudo e Escape larga a seleção e um corte
    por colar.
  - Arraste um ficheiro ou pasta para uma pasta para o mover, ou para a linha do projeto para o
    trazer de volta à raiz; os ficheiros abertos acompanham.
  - Os nomes em conflito ficam onde estão, com a razão na barra de estado. A própria pasta aberta
    nunca é eliminada, cortada nem muda de nome.
  - Estas teclas são comandos em **Atalhos de teclado**, marcados como Explorador, e podem ser
    mudadas lá ou no ficheiro de atalhos com `when = "filesExplorerFocus"`.
- **Filtrar ficheiros** (`Ctrl+Alt+F`, ou a lupa no cabeçalho do Explorador) filtra o projeto inteiro, não só
  as pastas abertas: os resultados aparecem em árvore, Enter abre o primeiro, a seta para baixo entra neles,
  Escape fecha o filtro. Procura num índice feito fora da linha de execução da interface e refeito ao
  atualizar.
- A **Ordenação** (nas Definições) ordena as pastas como o `explorer.sortOrder` do VS Code: pastas primeiro,
  misturadas, ficheiros primeiro, por tipo ou por data de alteração.
- As pastas são lidas numa linha de execução própria, por isso uma pasta lenta ou enorme nunca bloqueia a
  janela; ao atualizar, fica o que está à vista até chegar a lista nova. As linhas fora da vista são saltadas,
  por isso uma pasta com 20 000 ficheiros desliza como uma pequena.
- **Ficheiros partilhados com outros programas.** Copie ou corte no Explorador ou no Gestor de
  ficheiros e cole em qualquer programa (o Explorador de Ficheiros do Windows, um email, uma
  conversa): os próprios ficheiros, com os caminhos como texto para o que só aceita texto.
  - Os ficheiros copiados ou cortados noutro lado colam-se aqui; uma imagem na área de transferência
    cola-se como `image.png`. As cópias coladas nunca substituem um ficheiro.
  - No Windows, arraste linhas para fora da janela para as copiar ou ligar noutro lado (nunca para
    as mover, por isso nada sai do projeto ao arrastar).
  - Os ficheiros largados na janela são copiados para a pasta em que caem, escritos como caminhos
    entre aspas num terminal, anexados nos Agentes, ou abertos em qualquer outro sítio; uma pasta
    largada abre como projeto se não houver nenhum aberto, senão no Gestor de ficheiros.
  - O botão direito tem **Mostrar no gestor de ficheiros** (`Shift+Alt+R`, ou **Ficheiro: Mostrar no
    gestor de ficheiros**: o Gestor de ficheiros do Coiman abre na pasta dele, com ele escolhido),
    **Propriedades**, **Abrir no programa predefinido** e, no Windows, **Abrir com…**.
  - Os programas e scripts não se abrem desta forma. Os ficheiros que só existem dentro de outro
    programa (o anexo de um email, o conteúdo de um zip) não podem ser colados: guarde-os primeiro.
  - No Linux e no macOS, os ficheiros cortados e colados noutro programa são copiados, e os caminhos
    não vão como texto.

<!-- en: File Manager | 12dfc55f32c8 -->
### Gestor de ficheiros

- **Gestor de ficheiros**: pastas no lugar do editor, num painel ou em dois, cada um com separadores. Ao lado estão o projeto, a pasta pessoal e as suas pastas habituais, as unidades e os marcadores. Uma pré-visualização mostra os detalhes do ficheiro escolhido e as primeiras linhas.
  - **Propriedades** e **Abrir no programa predefinido** com o botão direito. O Coiman nunca abre o gestor de ficheiros do sistema: os ficheiros e pastas são mostrados e escolhidos aqui.
  - As colunas ordenam por nome (file2 antes de file10), tamanho, data ou tipo, pastas primeiro. Um filtro aceita palavras ou padrões como `*.rs`, e os ficheiros ocultos aparecem quando se pede.
  - Clique, Ctrl+clique e Shift+clique (ou Shift+setas) escolhem vários. Arraste-os para uma pasta para os mover, com Ctrl carregado para os copiar. Também se arrasta entre os painéis e o Explorador, nos dois sentidos, e a área de transferência é a mesma do Explorador.
  - Teclas: Enter abre, Backspace sobe, Alt+Esquerda e Alt+Direita andam para trás e para a frente, F2 muda o nome, F5 e F6 copiam e movem para o outro painel, F7 cria uma pasta, Delete manda para a Reciclagem (Shift+Delete elimina definitivamente, depois de perguntar), Tab muda de painel, Ctrl+T abre um separador.
  - Os ficheiros abertos acompanham o que muda de lugar ou de nome, e o trabalho por guardar é guardado antes de eliminar.
  - Os marcadores, as pastas dos painéis e os separadores ficam de uma execução para a outra.
  - Abrir ficheiro e Abrir pasta escolhem no Gestor de ficheiros, e não na janela do sistema. Uma barra diz o que está a ser escolhido, com Abrir e Cancelar; um duplo clique num ficheiro abre-o. Uma versão para Android mantém o seletor do Android, que é o que lhe dá acesso.
  - No Android, o Gestor de ficheiros lista também o armazenamento do telemóvel (depois de dado o acesso) e a pasta pessoal do Termux, quando podem ser lidos.
- O Coiman pede ficheiros e pastas no seu próprio Gestor de ficheiros, não na janela do sistema:
  Abrir ficheiro e Abrir pasta, Guardar como, Git: Clonar (a pasta para onde clonar), novos projetos
  Maven e de exemplo (a pasta onde os criar), Adicionar pasta à área de trabalho, pastas de plugins
  e de extensões do VS Code, um .vsix, imagens de fundo, ficheiros de pontos de paragem, cobertura,
  perfil, registo e hexadecimal, e as definições que são caminhos.
  - Uma barra por cima das pastas diz o que é pedido, com o botão que responde e Cancelar (Escape).
    **Nova pasta** cria um destino.
  - Ao guardar, pede um nome, diz quando substituiria um ficheiro, e pede o tipo certo (`.svg`,
    `.json`). Uma versão para Android mantém o seletor do Android, que é o que lhe dá acesso.
- Cada um desses pedidos abre onde foi deixado da última vez (cada um lembra-se do seu), guardado em
  `dialogs.json` na pasta de configuração.
- **Propriedades** (botão direito no Explorador ou no Gestor de ficheiros) mostra, numa janela do próprio
  Coiman, o tipo de um ficheiro ou pasta, o lugar, o tamanho (o conteúdo de uma pasta é contado numa linha de
  execução própria), as datas, as marcas de só de leitura e oculto, para onde aponta uma ligação e, no Linux e
  no macOS, as permissões.

<!-- en: Recently opened | 74c2ea7bffd1 -->
### Abertos recentemente

- Os projetos (pastas) recentes e os ficheiros recentes ficam separados, do mais novo para o mais
  antigo, com a última vez em que cada um foi aberto: 20 projetos e 30 ficheiros.
  - `Ctrl+R` (**Abrir recente**) lista os dois, e depois **Limpar os abertos recentemente...**; o ×
    de uma linha, ou Shift+Delete, retira-a e a lista fica aberta.
  - A página de boas-vindas mostra alguns de cada com um × em cada um, Mais e Limpar; **Ficheiro >
    Abrir recente** tem o mesmo com os seus lugares, e o menu do projeto (o nome da pasta no topo)
    lista os projetos recentes como a barra mostra o que está aberto: distintivo, nome, uma marca do
    Git se for um repositório e um × que o retira sem fechar o menu.
  - O menu tem a largura do nome mais comprido. A seguir, **Gerir recentes...**.
  - O que é eliminado no Coiman (no Explorador, no Gestor de ficheiros, ao anular e refazer, em
    trabalho terminado depois de uma paragem) sai da lista, com todos os ficheiros que estavam
    dentro de uma pasta eliminada; o que lá muda de nome ou de lugar continua na lista no lugar
    novo, com o que tinha dentro.
  - Uma pasta ou ficheiro que desapareceu de outra forma continua na lista, riscado e marcado como
    não encontrado, pois a unidade pode só estar desligada: ao abri-lo, o Coiman diz isso, e
    **Ficheiro: Remover dos recentes os que já não existem** retira-os todos.
  - Limpar pergunta primeiro. A lista está em `recent.json` na pasta de configuração; a lista
    antiga, só de pastas, ainda é lida.

<!-- en: Saving and reloading | 3e26aef241c4 -->
### Guardar e recarregar

- Guardar / Guardar como / Guardar tudo (`Ctrl+K S`)
- Guardar automaticamente (`files.auto_save`): depois de um intervalo, ou ao sair do ficheiro ou da janela.
  Guardar depois de um intervalo não acrescenta sempre uma entrada ao histórico local, e os ficheiros
  alterados no disco esperam por si
- **Guardar sem se perder a meio.** Um ficheiro não é esvaziado antes de ser escrito: primeiro
  escreve-se o que ele cresce, por isso um disco que enche deixa o texto antigo inteiro.
  - Entretanto, o texto novo inteiro fica em `recovery`, na pasta de configuração, já gravado no
    disco, e é retirado quando o ficheiro está completo (`files.safe_save`, ligado de origem).
  - Depois de uma falha ou de uma unidade perdida a meio de guardar, o arranque seguinte oferece-o:
    **Repor**, **Mostrar o texto guardado**, **Descartar** ou **Mais tarde**.
  - O ficheiro é escrito no mesmo lugar, por isso as permissões, as ligações e os fluxos dele ficam.
  - Um ficheiro que outro programa mudou desde que foi lido não é substituído às cegas: o Coiman
    para de guardar e a barra por cima do texto pergunta.
  - Vale também para Substituir nos ficheiros, merges, cadernos, definições, atalhos e o que as
    extensões escrevem.
- Sair sem perder nada: a pasta aberta, os separadores e o texto por guardar voltam no arranque seguinte, mesmo
  depois de uma falha (guardados a cada segundo em `<config>\session.json`; não pergunta se quer guardar ao sair)
- Mudanças de fora: os ficheiros editados por outros programas são recarregados quando o separador
  não tem alterações por guardar; senão, uma barra oferece Recarregar ou Manter o meu.
  - Os ficheiros eliminados são assinalados (guardar volta a criá-los). O Explorador e o índice da
    abertura rápida acompanham os ficheiros criados e eliminados
- Codificações: os ficheiros são detetados pela BOM, depois como UTF-8, e em último caso
  Windows 1252.
  - Clique na codificação na barra de estado para reabrir ou guardar com outra (UTF-8 com ou sem
    BOM, UTF-16 LE/BE, páginas de código do Windows e ISO, Shift JIS, GBK, Big5, EUC-KR...).
  - Guardar recusa os caracteres que a codificação não consegue representar, em vez de os perder
- Fins de linha: clique em `LF`/`CRLF` na barra de estado para converter o ficheiro (pode anular). Os ficheiros
  novos usam `files.eol` (`"auto"`, `"lf"`, `"crlf"`) e `files.encoding`

<!-- en: Undo and interrupted work | 5b3211a8d325 -->
### Anular e trabalho interrompido

- **Anular mover, mudar o nome e eliminar**: `Ctrl+Z` e `Ctrl+Y` com o teclado no Explorador ou no
  Gestor de ficheiros, ou **Ficheiro: Anular mover, mudar o nome ou eliminar** e o seu Refazer: as
  últimas 100 operações desde que a pasta foi aberta.
  - Os ficheiros abertos acompanham, o que foi eliminado volta da Reciclagem (Windows e Linux), e
    nada é escrito por cima: o que não pode voltar (o nome está ocupado, a pasta já não existe, saiu
    da Reciclagem) fica onde está, e a barra de estado diz porquê.
  - Eliminar definitivamente, as cópias e os ficheiros novos não se anulam.
- **Trabalho com ficheiros que parou a meio.** Copiar, mover, eliminar, ou um Substituir nos
  ficheiros que mude ficheiros no disco, mantém uma nota enquanto corre (em `operations`, na pasta
  de configuração), escrita no disco antes e depois de cada item.
  - Se o Coiman parar a meio (uma falha, um disco cheio, uma unidade perdida, a energia), o arranque
    seguinte mostra **Trabalho que foi interrompido**: o que era, e cada item feito, parado a meio
    ou por fazer.
  - **Terminar** faz o que falta (um item parado a meio é refeito do início, e o que lá estava dele
    vai para a Reciclagem); **Repor** manda as cópias feitas para a Reciclagem, devolve ao seu lugar
    o que foi movido, tira da Reciclagem o que foi eliminado, e devolve aos ficheiros substituídos o
    texto que tinham; **Deixar assim** mantém tudo como está; **Mais tarde** volta a perguntar da
    próxima vez.
  - Nada é escrito por cima, nada acontece sem ser pedido, e um ficheiro alterado entretanto fica
    como está. O que foi eliminado definitivamente não pode voltar.

<!-- en: The editor | 41e2cccae687 -->
## O editor

Escrever, ler e encontrar texto.

<!-- en: Writing code | ad072b75a654 -->
### Escrever código

- Edição como no VS Code: indentação automática com Enter (separa `{|}`), Home inteligente, `Ctrl+L` seleciona
  a linha, copiar e cortar a linha inteira sem seleção, `Ctrl+Enter` linha por baixo
- Os parênteses e as aspas escrevem-se aos pares, passam por cima do que fecha, envolvem uma seleção, e
  Backspace apaga um par vazio (`editor.auto_close_brackets`)
- A indentação segue o `.editorconfig`, depois a que o ficheiro já tem, depois `editor.tab_size` e
  `editor.insert_spaces`. O `.editorconfig` define também `trim_trailing_whitespace` e `insert_final_newline`
  ao guardar. As tabulações mostram-se com a largura de `editor.tab_size` colunas
- A indentação na barra de estado abre um seletor: espaços, tabulações, ou detetar a partir do conteúdo
- Vários cursores: `Ctrl+D` acrescenta a ocorrência seguinte, `Ctrl+Shift+L` seleciona-as todas, `Alt+click` e
  `Ctrl+Alt+Up/Down` acrescentam cursores. Seleção em coluna ao arrastar com `Shift+Alt` (a partir do cursor)
  ou com o botão do meio
- `Esc` volta a um só cursor. Anular e refazer (`Ctrl+Z`, `Ctrl+Y`) são por documento, palavra a palavra
- **Caminhos completados em texto**: em `"./`, `src="`, `href="`, `url(`, imports e `#include`, são oferecidos os ficheiros e pastas da pasta, pastas primeiro; escolher uma pasta lista o que tem dentro. `/` começa na pasta aberta. `editor.path_completion` desliga isto.
- Divida o editor com `Ctrl+\\` ou arrastando um separador para a metade direita; cada lado desliza por si.
  `Ctrl+1` / `Ctrl+2` passam de um para o outro, `Shift+Alt+0` muda a disposição, a divisória arrasta-se, e
  **Ver > Editor único** volta a um só. Arraste os separadores para os reordenar
- **Árvore do anular**: o que anula não se perde ao escrever outra coisa. **Editar: Mostrar a árvore do
  anular** lista todos os textos que o ficheiro teve desde que foi aberto, o mais recente primeiro, com o que
  cada um mudou e quando, e uma linha até ao texto de onde veio. Um clique vai para um deles, e `Ctrl+Z` e
  `Ctrl+Y` seguem esse ramo a partir daí. **Editar: Ir para o texto anterior** e **Ir para o texto seguinte**
  passam por todos, pela ordem em que foram feitos. Dura até o ficheiro ser fechado
- **Grupos de separadores**: clique com o botão direito num separador, ou execute **Separadores: Adicionar a
  um grupo novo...**, para juntar separadores sob um nome e uma cor, ou só uma cor. Um clique no nome recolhe
  o grupo; o separador que está à frente continua à vista. Arraste um separador para o meio dos de um grupo
  para o juntar, e para lá do fim do grupo para o retirar, ou arraste o nome para mover o grupo inteiro. Um
  clique com o botão direito no nome muda-lhe o nome ou a cor, desagrupa, ou fecha os separadores, perguntando
  pelos que têm texto por guardar. Os grupos voltam no arranque seguinte
- **Menu do botão direito** no texto: Ir para definição, definição do tipo, implementações e referências;
  Mudar o nome do símbolo, Correção rápida, Formatar documento; Anular, Refazer; Cortar, Copiar, Colar;
  Comentar/descomentar linha, Selecionar todas as ocorrências; a Paleta de comandos. Um clique com o botão
  direito fora da seleção leva primeiro o cursor para lá, como no VS Code; dentro dela, o menu atua sobre a
  seleção
- Marcadores: `Ctrl+Alt+K` põe e tira, `Ctrl+Alt+L` / `Ctrl+Alt+J` vão para o seguinte e o anterior,
  **Marcadores: Listar todos** abrange todos os ficheiros. Acompanham as suas linhas enquanto edita e ficam de
  uma sessão para a outra
- A vista desliza quando a roda ou as teclas a movem (`editor.smooth_scrolling`, Definições > Deslocamento
  suave); desligado, a roda e as teclas movem-na de uma vez, como faz o VS Code. Os saltos longos vão diretos
- **Minimapa** (`editor.minimap`, desligado de origem, ou **Ver: Mostrar/ocultar minimapa**): o
  ficheiro inteiro desenhado em pequeno, com as cores da sintaxe, no lugar da barra de deslocamento,
  e a parte à vista sob uma faixa mais clara.
  - Clique nele para trazer essa parte para o meio; arraste para deslizar. O minimapa de um ficheiro
    comprido move-se com a vista

<!-- en: Finding things | 5d4f57d34f73 -->
### Encontrar coisas

- Abertura rápida (`Ctrl+P`): índice da pasta feito em segundo plano (respeita o `.gitignore`, salta
  `target`/`node_modules`/`.git`), ordenado pelo nucleo, com as letras encontradas em destaque; Paleta de
  comandos (`Ctrl+Shift+P`), Ir para linha (`Ctrl+G`)
- Localizar no ficheiro (`Ctrl+F`); Localizar nos ficheiros (`Ctrl+Shift+F`) com as crates do
  ripgrep: procura enquanto escreve, os resultados vão chegando agrupados por ficheiro, distinguir
  maiúsculas, palavra inteira e regex, padrões de ficheiros a incluir e a excluir, ficheiros
  binários saltados; clicar num resultado seleciona o que foi encontrado.
  - Substituir nos ficheiros (`Ctrl+Shift+H`, ou o botão de substituir em Procurar em tudo, que traz
    o que foi escrito) abre a mesma folha com a linha de substituir.
  - **Doc** (ou **Procurar: Localizar na documentação**) fica-se pela documentação: ficheiros
    Markdown, reST, AsciiDoc e de texto inteiros, e no código só os comentários de documentação
    (`///`, `//!`, `/** */`, as docstrings do Python, os comentários do Go).
  - Substituir tudo fica desligado enquanto está ativo.
- Localizar e substituir (`Ctrl+F`, `Ctrl+H`): distinguir maiúsculas, palavra inteira, expressões regulares com
  grupos `$1`. A vista Procurar substitui em todo o projeto depois de mostrar quantos são; os ficheiros abertos
  mudam com possibilidade de anular e ficam por guardar, os outros mudam no disco (só UTF-8)

<!-- en: Syntax colors and guides | c335f4cebfdb -->
### Cores de sintaxe e guias

- Cores por Tree-sitter em Rust, Python, JavaScript/JSX, TypeScript/TSX, Java, C, C++, C#, Go, HTML, CSS, Bash,
  JSON, TOML, YAML e Markdown: análise incremental numa linha de execução em segundo plano, consultas só nas
  linhas à vista, cores do VS Code Dark+. Dobrar código, parênteses coloridos, alargar e encolher a seleção e a
  Estrutura funcionam em todas (em Python, JS/TS, Java, C/C++, C# e Go a Estrutura lista classes, interfaces,
  funções e métodos).
- Outras linguagens: cores por syntect, com pontos de retoma do analisador a cada 32 linhas
- Nos ficheiros HTML, o `<script>` e o `<style>` têm as cores e os parênteses coloridos da sua própria
  linguagem: JavaScript (TypeScript com `lang="ts"`, JSX com `type="text/babel"`) e CSS. Dados como
  `application/json` ou um mapa de importações leem-se como JSON; um script com outra coisa, como um modelo
  ou um shader, fica sem cores.
- Ficheiros Vue e Svelte: as tags, o `<script>` e o `<style>` têm cada um as suas cores. Um script lê-se como
  JavaScript, ou TypeScript com `lang="ts"`; um estilo como CSS, com o que o Sass e o Less acrescentam quando
  `lang` os indica. O código na marcação tem cores de código: `{{ }}`, `@click`, `:prop` e as diretivas `v-`
  em Vue, `{expressões}` e blocos como `{#if}` em Svelte. Um que fique aberto não estraga as cores do resto do
  ficheiro. Um template `lang="pug"` fica sem cores.
- Parênteses coloridos pela profundidade, em todas as linguagens com cores (pela árvore de sintaxe
  quando há uma, senão pelos âmbitos da gramática, por isso os que estão em texto e comentários
  ficam como estão).
  - Um parêntese que não fecha nada, ou fecha o tipo errado, fica vermelho. São usadas as cores
    `editorBracketHighlight` dos temas.
- Guias de indentação, com a do bloco em que está o cursor mais clara (a do bloco que uma linha
  abre, quando o cursor está na primeira linha dele), e uma linha na cor do próprio parêntese ao
  longo do par em que está o cursor, de onde abre até onde fecha.
  - Números de linha, e destaque da linha atual e do parêntese correspondente.
  - A correspondência, a guia do par, **Ir para parêntese** e o `%` do Vim passam por cima dos que
    estão em texto e comentários, como as cores os conhecem.
- Em HTML, XML, Vue, Svelte e JSX, o cursor no nome de uma tag emoldura essa tag e o seu par.
  - Os elementos encaixam-se por nome; os comentários, o texto de `<script>` e `<style>` e os
    valores dos atributos são saltados; os vazios e os que se fecham sozinhos não têm par.
  - Definições: **Parênteses coloridos**, **Guia de indentação ativa**, **Guia de pares de
    parênteses**, **Tags correspondentes**.
- Os controlos bidirecionais, os caracteres invisíveis e os da área de uso privado aparecem como um `?`
  vermelho, com um aviso por cima do ficheiro e **Seguinte** para os percorrer, dizendo o nome de cada um na
  barra de estado. Ficam no ficheiro até os apagar (`editor.unicode_warnings`)
- Editor próprio sobre uma estrutura de texto em árvore (`ropey`): só as linhas à vista são compostas e
  desenhadas, por isso ficheiros de um milhão de linhas continuam rápidos; os de mais de 16 MB ou 100 mil linhas
  abrem em modo de ficheiro grande (sem cores nem quebra de linha)

<!-- en: Snippets and macros | 8831695ca8f7 -->
### Snippets e macros

- Os seus próprios snippets (**Snippets: Gerir**): escreva um prefixo e carregue em Tab, ou **Snippets:
  Inserir snippet**. O texto deles usa `$1`, `${1:text}` e `$0`, e ficam em `<config>/snippets.toml`. Só a
  primeira paragem é selecionada; ainda não se passa de uma para a outra com Tab
- **Macros** fora dos modos Vim e Helix, que mantêm os seus registos: **Macro: Começar a gravar**, faça a
  coisa uma vez, **Macro: Parar de gravar** (ou clique no aviso de gravação na barra de estado), e depois
  **Macro: Repetir**, ou **Macro: Repetir várias vezes...** com um número até 10 000 ou `end` para seguir até
  ao fim do ficheiro. Grava o que é escrito e apagado, os movimentos do cursor e da seleção pelo teclado (para
  cima e para baixo por linhas, mesmo que haja texto quebrado ou dobrado), copiar, cortar e colar com uma
  área de transferência própria da macro, os comandos de edição (comentar, mover, juntar, ordenar, maiúsculas,
  ocorrência seguinte, cursores acima e abaixo, seleção e edição por estrutura, Emmet), e o que uma sugestão
  ou um snippet pôs no texto, tal como foi posto. Não grava cliques do rato, janelas, a barra de localizar,
  guardar, executar, Git, terminais nem extensões, nem mudanças longe do cursor (um import que uma sugestão
  acrescenta, o par de uma tag que mudou de nome): a barra de estado diz o que ficou de fora. Repetir é um só
  passo ao anular, funciona com vários cursores, e acaba no primeiro passo que não faça nada (não há mais
  resultados, a última linha), num limite, ou com Escape
  - **Macro: Guardar...** guarda uma com um nome em `<config>/macros.toml`, uma linha legível por
    passo (o início do ficheiro explica-as; **Macro: Editar as guardadas** abre-o); **Macro:
    Executar uma guardada...** lista-as.
    - O `.coiman/macros.toml` de um projeto de confiança acrescenta as suas. Uma macro com um erro é
      anunciada e fica de fora, e as outras funcionam.
    - Para dar uma tecla a uma, no ficheiro de atalhos: `key = "ctrl+alt+1"`,
      `command = "macros.runSaved"`, `name = "Quote line"`

<!-- en: Spelling | 0c27ee34ff26 -->
### Ortografia

Desligada até a ligar: Definições > **Ortografia**, ou **Ortografia: Ligar ou desligar** na
paleta de comandos. As palavras mal escritas ficam então com uma linha de pontos por baixo.

- **O que é lido**: comentários, cadeias de texto com três palavras ou mais, o texto das páginas
  HTML, e Markdown e texto simples do princípio ao fim. Código, nomes, caminhos, endereços e o que
  está entre `acentos graves` ficam de fora, tal como os nomes usados no código do próprio ficheiro.
- **Corrigir**: clique com o botão direito na palavra, ou prima `Ctrl+.` sobre ela, e escolha uma
  sugestão.
- **As suas palavras**: o mesmo menu adiciona uma palavra ao seu dicionário (`dictionary.txt`, junto
  das suas definições) ou ao da pasta (`.coiman/dictionary.txt`, que pode ir para o Git da equipa).
- **Línguas**: o inglês vem com o Coiman. As outras vêm do seu computador: no Windows, as línguas
  que adicionou para escrever; no Linux, os dicionários Hunspell instalados; no macOS, os que estão
  em `Library/Spelling`. Um par Hunspell `.aff` e `.dic` na pasta `dictionaries`, junto das suas
  definições, funciona em todos. Nada é descarregado.
- **Línguas da ortografia**, nas Definições, diz quais usar, como em `en, pt-PT`; uma palavra está
  certa se alguma delas a conhecer. Vazio é inglês e a língua da interface. `en` aceita a grafia
  britânica e a americana, `en-US` só a americana.

Chinês, japonês, coreano e tailandês não são verificados: não põem espaços entre as palavras.

<!-- en: Markdown preview | 3f8bf42c7768 -->
### Pré-visualização de Markdown

- Pré-visualização de Markdown (`Ctrl+K V`, **Ver > Pré-visualização de Markdown**) ao lado do editor, que se atualiza enquanto escreve. Lê CommonMark com as tabelas, listas de tarefas, riscado, notas de rodapé, alertas e matemática do GitHub ([pulldown-cmark](https://crates.io/crates/pulldown-cmark)), e desenha-o no próprio editor, sem motor web: nada num documento é executado.
  - **Matemática**: `$…$`, `$$…$$` e blocos
    ```math são compostos como o KaTeX os compõe, pelo [RaTeX](https://crates.io/crates/ratex-layout) com os tipos de letra do KaTeX (SIL Open Font License, em `core/data/math_fonts_LICENSE.txt`), neste computador: frações, raízes, índices, letras gregas, somatórios, integrais, matrizes, `cases`, `aligned`
    e os símbolos habituais.
    - Uma fórmula larga desliza para o lado. Um comando desconhecido aparece como está escrito, e
      uma fórmula que não possa ser lida mostra o seu texto.
  - **Blocos de código**: têm as cores do editor, a linguagem, um botão **Copiar**, e deslizam para o lado. As **tabelas** têm as colunas alinhadas, uma linha de cabeçalho e linhas às riscas, e deslizam para o lado quando não cabem.
  - **Listas de tarefas**: um clique numa caixa marca-a ou desmarca-a no texto, e Anular volta atrás. Num caderno, muda a célula.
  - **Notas de rodapé**: são numeradas, no fundo, com ligações para lá e de volta (↩). Os **alertas** (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`) têm o seu ícone e a sua cor.
  - **HTML**: `<details>` abre e fecha (com o Markdown que tiver dentro), e são lidos `<b>`, `<i>`,
    `<s>`, `<code>`, `<kbd>`, `<sub>`, `<sup>`, `<br>`, `<a>` e `<img>`.
    - `<h1>` a `<h6>` são títulos, como no topo de muitos README escritos para o GitHub, e `<p>`,
      `<div>` e `<hr>` são parágrafos e uma linha.
    - Outras tags que só arrumam a página (`<span>`, `<table>`…) são retiradas, e o texto delas
      fica. Qualquer outra tag (`<script>`, `<iframe>`, `<form>`…) aparece como o texto que é.
  - **Imagens**: as que estão ao lado do ficheiro (PNG, JPEG, GIF, WebP, BMP, SVG) são desenhadas.
    - Uma que esteja fora da pasta aberta mostra o seu caminho e um botão **Mostrar imagem**.
    - Uma que esteja na web mostra o endereço e um botão para a carregar, e diz que site é
      contactado ao fazê-lo: nada é obtido até clicar.
    - É então o `curl` do sistema que a obtém (até 16 MB, e um endereço `https` nunca por um
      inseguro) para `pictures`, na pasta de configuração, que guarda as últimas 200, por isso
      depois aparece a partir daí.
  - **Ligações**: abrem no navegador, abrem aqui o ficheiro que indicam, ou deslizam até um
    `#heading`, uma nota de rodapé ou um `<a id>`.
    - Antes de clicar, o fundo da pré-visualização mostra para onde leva a ligação sob o ponteiro;
      para um ficheiro fora da pasta aberta, é o caminho inteiro.
    - Ir para um título no editor, também a partir da Estrutura, trá-lo à vista na pré-visualização.
  - **Diagramas**: os blocos ```mermaid são desenhados como diagramas (fluxograma, classes, sequência, estados, ER, e os outros tipos que o Mermaid conhece) pelo [merman](https://crates.io/crates/merman), sem navegador, no tema claro ou escuro do Mermaid conforme o do editor; um diagrama que não possa ser desenhado mostra o seu texto e porquê. Os ficheiros `.mmd` e `.mermaid` são pré-visualizados como o seu diagrama. Os blocos ```plantuml (ou ```puml) e os ficheiros `.puml`, `.plantuml`, `.pu`, `.iuml` e `.wsd` são desenhados pelo próprio PlantUML, no modo escuro dele com um tema escuro: um `plantuml*.jar` em `tools/plantuml`, na pasta de configuração (executado com Java), ou um programa `plantuml` no PATH. O Coiman não transfere nada; sem o PlantUML, o bloco mostra o seu texto e onde o pôr. `@startuml`/`@enduml` são acrescentados quando faltam.

<!-- en: Programming languages | 046d39ad0e77 -->
## Linguagens de programação

Sugestões, erros e correções, e o que cada linguagem tem.

<!-- en: Converting code | 37abded2b052 -->
### Converter código

A extensão **Convert Code** (pack Code analysis) passa o ficheiro à frente para outra linguagem com os
compiladores que já tem, em pastas de confiança e depois de aprovados, e não instala nenhum. Execute
**Convert Code: Convert This File**; o painel **Convert Code** tem as escolhas e o resultado.

| De | Para | Com |
|---|---|---|
| C, C++ | Assembly, LLVM IR, o ficheiro sem os seus includes e macros | GCC ou Clang (LLVM IR: Clang) |
| Rust | Assembly, LLVM IR, MIR | rustc, para um ficheiro que não precise de outra crate nem de outro módulo |
| Java | Bytecode | `javac` e `javap` |
| Python | Bytecode | Python; o ficheiro não é executado |
| TypeScript | JavaScript | O TypeScript do projeto; sem ele, Node.js 22.13 ou mais recente, que tira os tipos mas não converte `enum` |

- **Cada linha do código fica por cima daquilo em que se tornou**, e um clique nela leva até lá. **This
  function** e **This line** mostram só a parte onde está o cursor. O que é só para o assembler, o
  linker e o depurador fica de fora, e os nomes de C++ e de Rust leem-se como no código.
- **Escolhas**: quanto se otimiza, a escrita da Intel ou da AT&T, mais opções para o compilador, e o
  processador: o deste computador, ARM64, RISC-V 64 ou WebAssembly (com o Clang, que aí só tem os seus
  próprios headers; o Rust precisa desse alvo instalado). As pastas de headers, as macros e a versão da
  linguagem vêm do `compile_commands.json` do projeto.
- **Again on each save** volta a converter o ficheiro sempre que é guardado.
- **Open as Text** e **Save Beside the File** dão o resultado inteiro, tal como o compilador o escreveu.
  Um ficheiro que já lá estivesse não é substituído.
- **Do both behave the same?** (C e C++, para este computador): compila o ficheiro sem otimizar,
  compila o resultado, executa os dois com cada linha de argumentos e a mesma entrada, e compara o que
  escrevem e os códigos de saída. Uma diferença que não seja a hora, um endereço ou um número ao acaso
  quer dizer que o código conta com algo que o C não garante. O ficheiro tem de ser um programa inteiro.
  Os dois correm com as suas permissões na pasta aberta, por isso o que lá escrevem é escrito duas vezes.

Em que outras conversões se pode confiar, e o que vem a seguir, está em [CONVERTING.md](CONVERTING.md).

<!-- en: Scripts and settings files | 98099b3ef4ae -->
### Scripts e ficheiros de configuração

A extensão **Scripts and Settings** (pack Code analysis) lê os scripts de shell, as linhas de cron e os
ficheiros de configuração enquanto escreve. Não executa nada nem se liga a nada. O que encontra aparece no
editor e no painel Problems; **Scripts: Show Scripts and Cron Lines** mostra a pasta inteira.

- **O que um script apaga ou substitui**, linha a linha, no painel. Há um problema quando:
  - uma variável que pode estar vazia faria de `rm -rf "$OUT/"*` apagar tudo no disco (com `${OUT:?}` o
    script para aí);
  - um `cd` pode falhar logo antes de um `rm`, que apagaria então na pasta errada;
  - um ficheiro é esvaziado antes de ser lido (`sort list > list`).
- **Onde um script funciona**: a sintaxe própria do bash num script que começa por `#!/bin/sh` é um
  problema. O que o bash e as ferramentas mais antigas de um Mac fazem de outra forma, e as linhas que
  acabam como no Windows, estão no painel. Outros sistemas, como o BusyBox, não são verificados.
- **Linhas de cron por palavras**, com a próxima execução por cima: num `crontab`, em `cron.d`, e em
  `cron:` ou `schedule:` num YAML (as do GitHub são em UTC). `*/7` não é de 7 em 7 minutos, e um dia que
  nenhum mês tem nunca chega: ambos são ditos.
- **Ficheiros de configuração lado a lado** (**Scripts: Compare Settings Files**): todos os `.env` de uma
  pasta, ou os `appsettings` do .NET, chave a chave. Diz quais são diferentes, o que o exemplo tem e falta
  no seu, e que valor ganha quando o programa corre, como o Next.js, o Vite, o .NET ou a maioria das
  bibliotecas `dotenv` os leem. O valor que o próprio código usa na falta de outro não é lido. Os valores
  de chaves que parecem secretas nunca são mostrados, só se são iguais.

O ShellCheck, quando o tem, encontra mais tipos de erros: veja [Language servers](#language-servers).

<!-- en: Run, debug and test | dc5c48e55409 -->
## Executar, depurar e testar

Iniciar programas, pará-los onde interessa, e ver se funcionam.

<!-- en: Run Program | c2fbc01dea7a -->
### Executar um programa

O botão verde na barra de título (ou `Shift+F10`, ou o menu Executar) guarda os seus ficheiros e
executa o ficheiro ativo como a linguagem dele se executa, num separador de terminal:

| Linguagem | O que é executado |
| --- | --- |
| Python | O `.venv`, `venv` ou `env` do projeto, se houver, senão `python` |
| JavaScript, TypeScript | `node` (o `tsx` do projeto para TypeScript, se tiver um) |
| Java | Encontra a classe com `main` e o seu package, mesmo a partir de outro ficheiro (pergunta se houver várias). `mvn exec:java` ou `gradle run` nesses projetos, senão `javac` e depois `java`. Ficheiros sem classe do Java 25 são executados diretamente |
| C, C++ | Procura o `main`, compila com `gcc`/`g++` ou `clang`/`clang++`, e executa. Projetos CMake, Make e Meson precisam de uma configuração de execução |
| Rust | `cargo run`, com `--bin` ou `--example` conforme o lugar do ficheiro (pergunta se houver vários binários). `rustc` fora do Cargo |
| Go | `go run .` num módulo, senão o ficheiro. Só `package main` |
| C# | `dotnet run --project`, ou só o ficheiro quando não há projeto (.NET 10) |
| Outras | Shell, PowerShell, batch, Ruby, PHP, Lua, Perl, R, Dart, Swift, Kotlin; o HTML abre no navegador |

O que a compilação produz vai para a pasta temporária do sistema, nunca para o seu projeto. Para tudo
o resto, use **Executar: Abrir configurações**.

O que Executar inicia escolhe-se na barra de título: **Ficheiro atual**, ou uma configuração. Escolher
uma com `Ctrl+F5` também a deixa escolhida, e a barra de estado diz isso. **Executar: Executar ficheiro
atual** (`Ctrl+Shift+F10`) e o ▶ ao lado do `main` executam sempre o ficheiro à frente, esteja o que
estiver escolhido. Todas as formas de executar guardam primeiro os ficheiros alterados. Os programas
começam na pasta em que o projeto está aberto.

- **Executar** (`Shift+F10`): o botão da barra de título só aparece nos ficheiros que podem ser
  executados, e a dica dele diz o programa e o comando antes de clicar (`(project)` quando o
  ficheiro representa o seu pacote).
  - Num projeto Cargo, o que é executado vem de `cargo metadata`: um ficheiro que inicia um alvo
    executa esse alvo (testes e benches por `cargo test` e `cargo bench`), e os módulos, a
    biblioteca e o `Cargo.toml` executam o programa do pacote.
  - C# lê `OutputType` e as soluções, C e C++ usam `add_executable` e `make run`, e os ficheiros
    `package.json`, `Makefile`, `Dockerfile` e Compose oferecem o que definem.
  - `F5` segue as mesmas regras para Rust, e diz isso nas outras linguagens. A margem também executa
    testes isolados de Go, Python e JavaScript ou TypeScript.
  - Tudo o resto diz porque não pode, ao lado do botão

<!-- en: Terminal | 54e6ad536c1b -->
### Terminal

- Terminal integrado (`` Ctrl+` ``): shells verdadeiras num pseudoterminal (ConPTY no Windows) com o
  emulador do alacritty, por isso a edição de linha do PowerShell e do bash, as cores e os programas
  de ecrã inteiro (vim, less, htop) funcionam.
  - Vários terminais em separadores (`` Ctrl+Shift+` `` para um novo), 10 000 linhas para trás
    (roda, `Shift+PageUp/Down`), arrastar para selecionar, `Ctrl+C` copia uma seleção ou interrompe,
    o botão direito copia, `Ctrl+V` cola (com marcas de colagem).
  - Uma colagem cujas linhas se executariam sozinhas, ou com caracteres que não se veem, é
    perguntada primeiro, com esses por extenso (`terminal.ask_before_paste`); os caracteres de
    controlo que tenha nunca são enviados.
  - **Terminal: Mover terminal para uma janela nova** tira-o do painel; fechar essa janela põe-no de
    volta.
  - Ctrl+clique em `file:line[:col]` no que aparece (`src/main.rs:12:5`, `File "a.py", line 3`,
    `Program.cs(10,7)`, `at x.js:4:2`) abre aí o ficheiro; com Ctrl carregado, um ficheiro que
    existe fica sublinhado.
  - **Perfis**: o ▾ ao lado do + (ou **Terminal: Novo terminal com perfil...**) inicia qualquer
    shell encontrada (Windows: PowerShell, PowerShell 7, Linha de comandos, Git Bash, MSYS2, WSL;
    nos outros, as shells em `/etc/shells`) ou uma sua, `[[terminal.profiles]]` com `name` e
    `command`.
  - **Terminal: New SSH Terminal...** (da extensão Remote over SSH) lista as máquinas com nome em
    `~/.ssh/config` e abre um terminal com `ssh` para a escolhida (é aí que o ssh pede palavra-passe
    ou frase secreta); o separador fica aberto depois de o ssh acabar, com as suas últimas palavras.
  - **Terminal: Dividir terminal** (o botão de dividir ou `Ctrl+Shift+5`) mostra um segundo terminal
    ao lado do ativo; um clique dá o teclado a um deles.
  - As shells abertas quando o Coiman fecha voltam a abrir da vez seguinte, nas suas pastas, com a
    divisão (`terminal.restore`); os programas executados num separador não.
  - **Maximizar painel** (o botão dos cantos, ou **Ver: Maximizar/restaurar painel**) dá ao painel
    todo o espaço que o editor tinha, e devolve-o.
  - A shell é a de `terminal.shell` (de origem: PowerShell no Windows, `$SHELL` nos outros).
  - **Cores dos comandos** (`terminal.highlight_commands`): o que se escreve na linha de uma shell
    (bash, zsh, Linha de comandos, PowerShell), e os comandos enviados antes, levam as cores do
    tema: comandos, palavras-chave, opções, texto, variáveis, operadores, comentários.
  - Uma linha a que a própria shell dá cor (PowerShell com PSReadLine, fish) fica como está, e as
    dos outros programas também
- Localizar no terminal (`Ctrl+F` num terminal): inclui o que já passou, através de linhas quebradas, com
  distinção de maiúsculas; `Enter` e `Shift+Enter` percorrem os resultados
- O histórico de comandos do terminal, as sugestões e os comandos do projeto vêm com a extensão **Terminal
  Commands** (ver [Extensions that come with Coiman](#extensions-that-come-with-coiman)).

<!-- en: Debugging (CodeLLDB) | c843c999d824 -->
### Depuração (CodeLLDB)

O Coiman IDE depura através do [CodeLLDB](https://github.com/vadimcn/codelldb), pelo Debug Adapter
Protocol. Usa `debug.codelldb_path`, depois a sua própria cópia em `<config>\codelldb`, depois uma extensão
CodeLLDB instalada no VS Code. Se não encontrar nenhum, a vista Depuração oferece-se para o transferir (cerca
de 135 MB depois de descompactado). Nada é transferido sem clicar em **Transferir**.

- **Começar**: `F5` compila com o cargo e depura um binário (pergunta qual quando há vários). O botão do inseto
  ao lado de Executar na vista Testes, ou `Ctrl+; Ctrl+C`, depura o teste no cursor. O programa corre num
  separador de terminal, por isso também pode ler o que lhe escrever.
- **Depurar com prints**: os valores escritos por `dbg!` em qualquer terminal ou nos testes
  juntam-se no painel **DBG**, onde um filtro os reduz e clicar num lugar vai para a chamada.
  - O último valor, e quantos foram escritos, aparecem ao lado de cada chamada enquanto a linha
    ainda a tiver.
  - **Rust: Remover dbg! deste ficheiro** e **Rust: Remover dbg! da área de trabalho** retiram as
    chamadas e deixam o que elas calculam: `dbg!(f(x))` passa a `f(x)`, e `dbg!(x);` sai por
    inteiro.
  - Na área de trabalho pergunta primeiro, e deixa os ficheiros abertos e por guardar, para rever ou
    anular. As chamadas com comentários ficam.
  - Ainda por fazer: comparar com pontos de registo, e ler `dbg!` na Consola de depuração
- **Pontos de paragem**: `F9` ou um clique à esquerda de um número de linha. **Depurar: Adicionar ponto de
  paragem condicional...** só para quando uma expressão é verdadeira. **Depurar: Adicionar ponto de registo...**
  escreve uma mensagem na Consola de depuração sem parar. A lista PONTOS DE PARAGEM liga-os, desliga-os e
  retira-os.
- **Pontos de paragem em funções**: escreva o nome de uma função em PONTOS DE PARAGEM (Enter) para parar quando
  ela é chamada, com os depuradores que os aceitam (gdb, CodeLLDB, debugpy, Delve, js-debug).
- **Pontos de paragem em exceções**: a lista EXCEÇÕES mostra o que o depurador oferece, como as exceções de C++
  do gdb quando são lançadas, relançadas ou apanhadas, ou as do debugpy lançadas e não apanhadas. As escolhas
  ficam para a sessão seguinte.
- **Pontos de paragem em dados**: com o programa parado, **ao mudar**, ao lado de uma variável, faz
  parar quando ela é escrita.
  - O CodeLLDB usa pontos de paragem em dados; o gdb, cujo adaptador não os tem, usa o seu próprio
    watchpoint na memória da variável (`watch -location`), por isso só os nomes no topo de um âmbito
    o oferecem aí.
  - Duram a sessão.
- **Grupos de pontos de paragem**: clique com o botão direito num ponto de linha ou de função em
  PONTOS DE PARAGEM e escreva um nome para começar um grupo, ou mude-o para um que exista, ou tire-o
  do seu.
  - Cada grupo aparece sob o seu nome com quantos tem; a caixa liga-os ou desliga-os todos (meio
    cheia quando só alguns estão ligados), e a cruz desfaz o grupo e deixa os pontos.
  - Os grupos ficam de uma execução para a outra e vão nas exportações.
- **Exportar e importar**: **Depurar: Exportar pontos de paragem...** guarda os de linha, função e
  exceção num ficheiro JSON (os caminhos dentro do projeto são relativos, por isso o ficheiro viaja
  com ele); **Importar pontos de paragem...** junta os de um ficheiro aos que já tem.
  - Os dois estão também em PONTOS DE PARAGEM. Sem exportar, os pontos de linha, função e exceção de
    cada projeto ficam de uma abertura do programa para a outra.
- **Depuração remota**, a extensão Remote Debugging do pack Containers (`workspace-read`,
  `workspace-write`; programas `ssh`, `scp`), no seu painel: **Debug: Remote (gdbserver)...** depura
  com o gdb um programa noutra máquina, usando uma cópia da mesma compilação aqui para os símbolos.
  - **Start gdbserver over ssh** executa `ssh host gdbserver :PORT program args` com sessão só por
    chave (sem pedir palavra-passe), e `-L` traz a porta para aqui (para outra porta local se o
    mesmo número estiver ocupado); **Copy the program there first** envia-o com o scp.
  - **ssh options** vão para o ssh e o scp (`-i key`, `-o Port=2222`, `-F file`). **Connect to a
    gdbserver running** liga-se a `host:port`.
  - O gdbserver para o programa quando o gdb se liga; Continuar leva-o até aos pontos de paragem.
  - Se o gdb não ouvir nada durante 15 segundos, a consola de depuração diz isso (máquina ou porta
    erradas, gdbserver parado), e Parar desiste.
  - Parar termina o programa, o gdbserver e o ssh; Reiniciar volta a começar tudo. O formulário fica
    em `.coiman/remote_debug.toml`, no projeto.
- **Ligar a um processo**: **Depurar: Ligar a um processo...** (também no menu Executar) lista o que
  está a correr, e depois pergunta com que depurador: gdb, CodeLLDB, debugpy, js-debug ou Delve, o
  mais provável primeiro (debugpy para `python.exe`, js-debug para `node.exe`).
  - Parar desliga-se e deixa o programa a correr. Ligar o debugpy a um Python que não o tenha
    oferece instalá-lo primeiro.
- **Controlos**: `F5` continuar, `F10` passar por cima, `F11` entrar, `Shift+F11` sair, `F6` pausar, `Shift+F5`
  parar, `Ctrl+Shift+F5` reiniciar.
- **Vista Depuração** (`Ctrl+Shift+D`): variáveis, expressões a observar, pilha de chamadas e pontos de paragem.
  Os tipos do Rust aparecem legíveis, através dos formatadores de Rust do CodeLLDB: `Vec` e `HashMap` com o
  tamanho e os itens, `String`, `Option`. As variáveis abertas continuam abertas ao avançar passo a passo.
- **Consola de depuração** (`Ctrl+Shift+Y`): as mensagens dos pontos de registo e o código de saída. Com o
  programa parado, calcula expressões no nível escolhido da pilha. Comece os comandos do LLDB por `` ` ``.
- **Sem entrar na std**: avançar passo a passo salta `std`, `core` e `alloc`. Ponha
  `debug.step_into_std = true` para entrar nelas.

<!-- en: Run, test and check (Cargo) | 49b5ac555c9d -->
### Executar, testar e verificar (Cargo)

- **Configurações de execução**: ficam em `.coiman/launch.toml` (faça commit dele para as
  partilhar): `name`, `command` (executado pela shell, por isso pipes e `&&` funcionam), e, se
  quiser, `cwd` e `env`.
  - Sem o ficheiro, o Coiman IDE oferece o que o Cargo já diz: executar cada binário, testar, e
    correr check e clippy na área de trabalho.
  - O seletor **Ficheiro atual** da barra de título define o que Executar inicia: o ficheiro ativo,
    ou uma configuração, lembrada por pasta.
  - `Ctrl+F5` executa a configuração escolhida (pergunta da primeira vez), **Executar: Escolher e
    iniciar configuração...** escolhe outra, **Executar: Abrir configurações** cria o ficheiro.
  - Cada execução tem um separador de terminal que fica aberto com o código de saída.
- **Vista Testes** (ícone do balão de laboratório): todos os `#[test]` (e `#[tokio::test]`,
  `#[rstest]`, `#[test_case]`) encontrados no código, agrupados por ficheiro e módulo, com o último
  resultado.
  - Execute todos, um ficheiro, um módulo ou um teste. Também há botões de execução na margem do
    editor, ao lado de cada teste e módulo de testes, que mostram se passou ou falhou.
  - `Ctrl+; C` executa o teste no cursor, `Ctrl+; F` o ficheiro atual, `Ctrl+; A` todos.
- **Programa que corre os testes**: `cargo test`, ou `cargo nextest` quando está instalado
  (`cargo.test_runner = "auto" | "cargo" | "nextest"`). O que escrevem aparece no painel **Saída**
  (`Ctrl+Shift+U`); uma execução pode ser cancelada.
- **Check e clippy**: **Cargo: Check** e **Cargo: Clippy** põem os erros e avisos do compilador em
  Problemas e no editor. `cargo.check_command = "clippy"` faz o rust-analyzer correr o clippy em vez
  do check sempre que guarda.

<!-- en: Git and review | 667702bf5e1e -->
## Git e revisão

Commits, ramos, conflitos e leitura de alterações.

<!-- en: Source control (Git) | c9c3cb522113 -->
### Controlo de código (Git)

Usa o programa `git`, como o VS Code. Fetch, pull, push, clonar e publicar usam a rede, e só quando
o pede. Todo o trabalho do Git corre em segundo plano.

- **Configurar**: o Controlo de código diz quando o Git não está instalado (com uma ligação para
  git-scm.com).
  - Quando o Git não sabe o seu nome e email, um cartão avisa e abre um formulário: são o que o Git
    escreve em cada commit, definidos para todos os repositórios (`git config --global`) ou só para
    este, e o formulário explica que iniciar sessão no GitHub não os define (o GitHub liga os
    commits à sua conta por esse email).
  - Se já os souber, uma linha diz com que nome faz commits, com **Alterar** (**Git: Definir autor
    dos commits**).
- **Começar um repositório**: uma pasta que não o seja oferece **Inicializar repositório**
  (`git init`, primeiro ramo `main`) e **Clonar repositório...** (**Git: Clonar**): um URL, depois a
  pasta onde fica; abre quando termina.
- **Remotos**: listados em Remotos, cada um com um × para o remover; um formulário acrescenta outro
  (o primeiro é `origin`). **Publicar no GitHub** cria o repositório no GitHub, acrescenta-o como
  `origin` e faz push, através do programa do GitHub (`gh`, com sessão iniciada por `gh auth login`);
  sem ele, diz de que outra forma se faz.
- **O que um commit deixaria para trás**: antes de o fazer, procura nas linhas que acrescenta
  chamadas ao depurador (`dbg!`, `debugger;`, `breakpoint()`, `var_dump`…), testes a correr sozinhos
  (`it.only`), marcas de conflito, e prints num ficheiro que não tinha nenhum.
  - Ficam numa lista, um clique abre cada um, e **Fazer commit na mesma** avança.
  - Não pergunta por comentários, por linhas marcadas com `leftover:ok`, nem pelo que vem de um
    merge; `git.ask_leftovers` desliga isto.
- Por baixo do ramo, uma linha diz em que ponto está: em dia com `origin/main`, commits por enviar
  ou por receber, ainda não está no remoto (Push publica-o), ou ainda sem remoto.
- Os erros do Git vêm com o que significam e o que fazer: autor por definir, iniciar sessão, uma
  chave SSH recusada, um ramo sem upstream, um push rejeitado, um remoto não encontrado, sem ligação.
- **Git Graph**, uma extensão do pack Git (`workspace-read`; programa `git`), num painel (**Git:
  Show Graph**): os commits de todos os ramos, com linhas para ramos e merges, nomes de ramos e
  etiquetas, autor e idade; um clique lista os ficheiros de um commit (**Show change** mostra um
  deles).
  - Clique com o botão direito num commit para fazer **cherry-pick** dele para o ramo atual,
    **revertê-lo**, **criar um ramo** ali, ou fazer **rebase interativo a partir dali**: os commits
    seguintes, do mais antigo para o mais recente, para mover para cima e para baixo (↑ ↓) e
    escolher pick, reword, squash, fixup ou drop (mudar uma mensagem faz reword), e depois **Start
    rebase**.
  - Num ramo (ou commit) há também: **Compare with the Current Branch** (os commits que só existem
    em cada um, e os ficheiros que mudou desde que se separaram, cada um a abrir a sua alteração),
    **Merge into the Current Branch** e **Rebase the Current Branch onto**.
- **Worktrees** (o botão no topo do Git Graph, ou **New Worktree for…** num ramo): as pastas de
  trabalho do repositório, cada uma no seu ramo, com **Open** (como projeto) e **Remove…** (pergunta
  primeiro; **Even with changes** força).
  - Uma nova leva um ramo (um que já exista, ou **New branch** a partir do commit atual) e uma
    pasta, com o nome `<repositório>-<ramo>` ao lado dele, a não ser que escreva outro.
  - As que já não têm pasta podem ser esquecidas.
  - Enquanto um merge, cherry-pick, revert ou rebase espera por conflitos, o gráfico diz isso, com
    **Resolve conflicts…** (a janela Conflitos de merge), **Continue** e **Abort**.
  - **Refresh** volta a ler o gráfico depois de trabalho feito noutro lado.
- **GitHub Actions**, uma extensão do pack Containers (`workspace-read`; programa `gh`) (**GitHub:
  Show Actions**): o painel lista as últimas execuções dos workflows do repositório (ou **Only
  failed**, só as que falharam), cada uma com o workflow, o ramo, o estado e a idade.
  - Uma execução mostra os seus jobs e passos; uma que falhou tem **Log of what failed** (só os
    erros e as linhas antes de cada um, ou o registo inteiro, até 3000 linhas), **Re-run failed
    jobs…** (pergunta primeiro: gasta minutos do GitHub), **Open on GitHub**, e **Open in workflow**
    num passo que falhou, na sua linha do ficheiro do workflow.
  - Tudo passa pelo programa `gh` e pela sua sessão do GitHub.
- **Conflitos de merge** (**Git: Resolver conflitos de merge**, ou o botão no Controlo de código):
  enquanto um merge, cherry-pick, revert ou rebase espera por conflitos, cada ficheiro em conflito
  mostra-os lado a lado, o atual e o recebido (e aquilo de que ambos partiram, quando o Git o
  escreveu), com **Aceitar o atual**, **Aceitar o recebido**, **Aceitar ambos** e **Ambos, o recebido
  primeiro**, ou um resultado escrito à mão e **Usar este resultado**; **Abrir no editor** para tudo
  o resto. **Marcar como resolvido** põe o ficheiro no stage; **Continuar** avança quando todos
  estiverem, e **Abortar** desiste da operação.

- **Marcas na margem**, ao lado dos números de linha: verde para linhas acrescentadas, azul para
  alteradas, cunha vermelha para apagadas, em comparação com o índice.
  - Clique numa para ver as linhas antigas e **Pôr no stage** ou **Reverter** só essa alteração;
    `Alt+F5` / `Shift+Alt+F5` saltam entre alterações; `Ctrl+K Ctrl+Alt+S` põe no stage e
    `Ctrl+K Ctrl+R` reverte a alteração no cursor, ou só as linhas selecionadas quando há uma
    seleção.
  - Reverter muda o texto no editor, por isso pode ser anulado.
- **Autoria na linha**, depois do texto da linha do cursor (quem a mudou, quando e em que commit),
  incluindo alterações por guardar; `git.blame_inline` ou **Git: Mostrar/ocultar autoria na linha**
  desliga-a.
- **Vista Controlo de código** (`Ctrl+Shift+G`): a mensagem do commit (`Ctrl+Enter` faz o commit),
  os ficheiros no stage, fora dele e em conflito, com pôr no stage, retirar e descartar (descartar
  pergunta primeiro), e **Pôr tudo no stage e fazer commit** quando não há nada no stage.
  - **Pull**, **Push** (que publica um ramo novo) e **Fetch** mostram quantos commits há em cada
    sentido; só correm quando o pede, com as suas credenciais do Git.
  - **Corrigir o último commit** substitui o último commit. **Stash** guarda todas as alterações à
    parte, com **Aplicar**, **Pop** e **Descartar** em cada stash.
  - **Histórico** lista os últimos 200 commits; clique num para ver os seus ficheiros, e num
    ficheiro para ver o que o commit mudou (**Git: Mostrar histórico**).
- **Diferenças lado a lado**: clique num ficheiro para comparar o índice com a pasta de trabalho (ou
  o HEAD com o índice, nos ficheiros no stage), com pôr no stage, reverter ou retirar em cada
  alteração, ir para a anterior ou a seguinte e **Ignorar espaços em branco**.
- **Ramos**: o ramo na barra de estado (com `*` quando há alterações sem commit, e quantos commits
  está à frente e atrás) abre **Git: Checkout para...**, que também cria um ramo. A mudança corre em
  segundo plano, e os ficheiros abertos são relidos quando mudam.
- **Git Tools**, uma extensão do pack Git (`workspace-read`, `workspace-write`; programa `git`), num
  painel com um separador para cada ferramenta:
  - **Search History** (**Git: Search History...**): commits por palavras na mensagem, por autor,
    por ficheiro ou pasta, ou por uma alteração: **Added or removed text** encontra os commits em
    que um nome ou texto entrou ou saiu (`git log -S`), **Changed lines matching** leva uma
    expressão regular (`-G`).
    - Pode limitar-se a um ficheiro ou pasta, e abranger todos os ramos.
    - Um commit lista os seus ficheiros (um clique mostra o que mudou em cada um) e, numa procura
      por alteração, as linhas que correspondem.
  - **Submodules** (**Git: Submodules**): a pasta de cada um, o estado (em dia, por obter, noutro
    commit, em conflito), o URL e o ramo, com **Fetch** (no commit registado), **Newest** (o commit
    mais recente do seu ramo; faça commit para o registar) e **Remove…** (pergunta primeiro).
    **Fetch all** obtém-nos todos; um URL e uma pasta acrescentam outro.
  - **Hooks** (**Git: Hooks**): os scripts que o Git executa em certos pontos do seu trabalho, cada
    um ligado, desligado, só um exemplo, ou nenhum.
    - **Create** escreve um script de shell e abre-o, **Off** muda-lhe o nome para o Git o ignorar
      (**On** volta a ligá-lo), **Run** executa-o agora como o Git o faria e mostra o que escreveu.
    - Um `core.hooksPath` definido por uma ferramenta como o Husky também aparece.
  - **.gitignore** (**Git: Explain .gitignore**): todas as regras, de que ficheiro e linha vêm, e o
    que cada uma esconde agora (um clique lista-o); uma regra que não esconde nada pode sair.
    **Why is … ignored?** diz que regra esconde um caminho; **New rule** mostra o que uma regra
    esconderia (e os ficheiros já seguidos pelo Git a que corresponderia, que continuam seguidos)
    antes de **Add to .gitignore**.

<!-- en: Understanding a project | d57531a606eb -->
## Perceber um projeto

Desenhos, relatórios e verificações de um projeto inteiro.

<!-- en: Web, data and devices | da8e9ca685e8 -->
## Web, dados e dispositivos

Ferramentas para um tipo de trabalho, cada uma numa extensão.

<!-- en: Agents and extensions | 4c802514763d -->
## Agentes e extensões

Trabalhar com um agente de IA, e acrescentar ao Coiman.
