"""Writes index.html (English) and pt/index.html (Portuguese) from the one page below.

Run it from anywhere: python site/make.py. Each text is written as [[English||Português]].
"""
import re
from pathlib import Path

HERE = Path(__file__).parent
VERSION = re.search(r'^version = "([^"]+)"', (HERE.parent / "crates/coiman-ide/Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
GH = "https://github.com/ManuelCoimbra/coiman-ide"
DOC = GH + "/blob/main/"

# assets/icon/coiman.svg, its colours from the theme: the accent, and deep shades of it, as in the app.
LOGO = (
    '<svg class="logo" viewBox="0 0 256 256" aria-hidden="true"><defs><linearGradient id="deep" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" class="top"/><stop offset="1" class="low"/></linearGradient></defs>'
    '<polygon class="hex" points="128,10 230,69 230,187 128,246 26,187 26,69"/>'
    '<path class="c" d="M 178 78 A 66 66 0 1 0 178 178"/>'
    '<circle class="node" cx="178" cy="78" r="20"/><circle class="node" cx="69" cy="128" r="20"/><circle class="node" cx="178" cy="178" r="20"/>'
    '<rect class="ed-out" x="112" y="105" width="46" height="46" rx="5"/><rect class="ed-in" x="123" y="116" width="24" height="24" rx="2"/></svg>'
)

FILE = '<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3h8l4 4v14H6zM14 3v4h4"/></svg>'
FOLDER = '<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h6l2 2h10v11H3z"/></svg>'
PLAY = '<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3l15 9-15 9z"/></svg>'
GLASS = '<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M16 16l5 5"/></svg>'


# Motion: theme.js and style.css, with no library. Techniques: pinned scroll scenes, an exploded view that
# assembles, word-by-word arrival, line lighting, clip-path births, depth parallax, slow floating loops.
# All of it is left out with reduced motion, and without the script the page is whole and still.
def editor(anchor, name, crumb, body, raw=False):
    inside = body if raw else f'<div class="in">{body}</div>'
    return (
        f'<section class="ed" id="{anchor}" aria-label="{name}"><div class="tab" aria-hidden="true">{FILE}{name}</div>'
        f'<div class="crumb" aria-hidden="true">coiman › {crumb}</div>{inside}</section>'
    )


def links(*items):
    return "".join(f'<li><a href="#{a}">{FILE}{n}</a></li>' for a, n in items)


def line(when, what, none=False):
    return f'<li><b>{when}</b><{"span class=no" if none else "i"}>{what}</{"span" if none else "i"}></li>'


def row(title, text, picture="", flip=False):
    return f'<div class="row{" flip" if flip else ""}"><div><h3>{title}</h3><p>{text}</p></div>{picture}</div>'


def picture(src, w, h, alt, lazy=True, caption=""):
    cap = f"<figcaption>{caption}</figcaption>" if caption else ""
    return f'<figure><img src="@{src}" width="{w}" height="{h}"{" loading=lazy" if lazy else ""} alt="{alt}">{cap}</figure>'


def part(title, text):
    return f"<div><h3>{title}</h3><p>{text}</p></div>"


def step(version, what, when):
    return f"<tr><th scope=row>{version}</th><td>{what}</td><td>{when}</td></tr>"


CODE = """/// Moves each pair's first to its second, in order.
/// Nothing is ever written over: what can't be put
/// back stays where it is, with why.
pub fn move_pairs(pairs: &[(PathBuf, PathBuf)]) {
    for (from, to) in pairs {
        let why = if !there(from) {
            Some("it isn't there any more")
        } else if there(to) && !same(from, to) {
            Some("the name is taken there")
        } else {
            file_ops::move_to(from, to).err()
        };
        match why {
            None => moved.push((from, to)),
            Some(why) => failed.push(why),
        }
    }
}"""


def colored(code):
    """Enough of Rust's colours for the sample."""
    token = re.compile(r"(///[^\n]*)|(\"[^\"]*\")|\b(pub|fn|for|in|let|if|else|match)\b|\b(Some|None|PathBuf)\b|\b([a-z_]+)(?=\()")
    names = ("rem", "str", "kw", "ty", "fn")

    def paint(m):
        i = next(i for i in range(5) if m.group(i + 1))
        return f'<span class="{names[i]}">{m.group(0).replace("&", "&amp;").replace("<", "&lt;")}</span>'

    out, at = [], 0
    for m in token.finditer(code):
        out.append(code[at : m.start()].replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;"))
        out.append(paint(m))
        at = m.end()
    out.append(code[at:].replace("&", "&amp;").replace("<", "&lt;"))
    return "".join(f"<li>{line or ' '}</li>" for line in "".join(out).split("\n"))


SAMPLE = (
    '<figure class="sample"><div class="sbar" aria-hidden="true"><b></b><b></b><b></b><span>src › project › file_undo.rs</span></div>'
    f'<ol>{colored(CODE)}</ol>'
    '<figcaption>[[Coiman\'s own code, shortened. Choose a theme on the left.||O código do próprio Coiman, abreviado. Escolha um tema à esquerda.]]</figcaption></figure>'
)

NOTHING = '[["nothing"||"nada"]]'

HEX = '<svg class="hexline" viewBox="0 0 256 256" aria-hidden="true"><polygon points="128,10 230,69 230,187 128,246 26,187 26,69"/></svg>'


def words(text):
    """Each word on its own, to arrive one after the other; read as one line."""
    def one(t):
        return " ".join(f'<span class="w" style="--i:{n}"><span>{w}</span></span>' for n, w in enumerate(t.split()))
    en, pt = text
    return f"[[{one(en)}||{one(pt)}]]"


# The picture's parts: name, depth, left, top, width and height in its own pixels.
PARTS = (("bar", 4, 0, 0, 1920, 51), ("side", 2, 8, 51, 310, 925), ("code", 3, 322, 51, 1592, 925), ("dock", 5, 752, 976, 418, 54))
PIECES = "".join(
    f'<div class="piece {n}" data-depth="{d}" aria-hidden="true" style="--x:{x};--y:{y};--w:{w};--h:{h}"></div>' for n, d, x, y, w, h in PARTS
)

opening = f"""<section class="scene open" id="welcome" data-scene="opening" aria-labelledby="top"><div class="stick">
<div class="layer depth-0" data-depth="0" aria-hidden="true"></div>
<div class="layer depth-1" data-depth="1" aria-hidden="true"><i class="glow a"></i><i class="glow b"></i></div>
<div class="layer depth-2" data-depth="2" aria-hidden="true">{HEX}{HEX}</div>
<div class="layer depth-3" data-depth="3"><div class="app" role="img" aria-label="[[Coiman IDE with a Rust file open: the project tree on the left, the code, and a run button at the top.||O Coiman IDE com um ficheiro Rust aberto: a árvore do projeto à esquerda, o código e um botão de execução em cima.]]">{PIECES}</div></div>
<div class="layer depth-4 words" data-depth="4"><h1 id="top">{words(("Your code stays on your computer.", "O seu código fica no seu computador."))}</h1>
<p class="lead">[[A whole IDE, written in Rust without Electron. It opens no connection unless you ask for one.||Um IDE completo, escrito em Rust e sem Electron. Não abre nenhuma ligação sem que o peça.]]</p>
<div class="acts"><a class="go" href="{GH}/releases/latest">[[Download for Windows or Linux||Transferir para Windows ou Linux]]</a>
<a href="#download">[[Every way to install||Todas as formas de instalar]]</a></div></div>
<div class="layer depth-5" data-depth="5" aria-hidden="true"><i class="node n1"></i><i class="node n2"></i><i class="node n3"></i></div>
</div></section>"""


def hush(n, when):
    return f'<p class="hush" style="--i:{n}"><span>{when}</span> <b>[[nothing.||nada.]]</b></p>'


quiet = f"""<section class="scene quiet" data-scene="quiet" aria-label="[[What it connects to||A que se liga]]"><div class="stick">
<div class="layer depth-0" data-depth="0" aria-hidden="true"></div><div class="layer depth-1" data-depth="1" aria-hidden="true"><i class="glow a"></i></div>
<div class="layer depth-2" data-depth="2" aria-hidden="true">{HEX}</div>
<div class="layer depth-4 words" data-depth="4">
{hush(0, "[[When it starts, it connects to||Ao iniciar, liga-se a]]")}
{hush(1, "[[While you type,||Enquanto escreve,]]")}
{hush(2, "[[To look for updates,||Para procurar atualizações,]]")}
</div></div></section>"""

sample = f"""<div class="hero"><div><h2 class="t">[[Written to be read||Escrito para ser lido]]</h2>
<p class="lead">[[Coiman is open, from the first line to the last. This is the part that puts moved files back.||O Coiman é aberto, da primeira à última linha. Esta é a parte que põe de volta os ficheiros movidos.]]</p>
<ul class="facts"><li><b>0</b> [[connections when it starts||ligações ao iniciar]]</li><li><b>MIT</b> [[free and open source||gratuito e de código aberto]]</li><li><b>{VERSION}</b> [[the latest version||a versão mais recente]]</li></ul></div>
{SAMPLE}</div>"""

privacy = f"""<div class="in" style="padding-bottom:6px"><h2 class="t">[[Everything it connects to||Tudo a que se liga]]</h2>
<p class="lead" style="margin-bottom:6px">[[And when you ask? No account, no telemetry, no built-in AI. This is the whole list.||E quando o pede? Sem conta, sem telemetria, sem IA incluída. Esta é a lista completa.]]</p></div>
<ol class="toml">
{line("[[When it starts||Ao iniciar]]", NOTHING, True)}
{line("[[While you type||Enquanto escreve]]", NOTHING, True)}
{line("[[To look for updates||Para procurar atualizações]]", NOTHING, True)}
{line("[[When you push, pull or fetch||Ao fazer push, pull ou fetch]]", "[[your Git server, through Git||o seu servidor Git, através do Git]]")}
{line("[[When you send a request||Ao enviar um pedido]]", "[[the address you see, through curl||o endereço que vê, através do curl]]")}
{line("[[When you load a picture in a document||Ao carregar uma imagem num documento]]", "[[the address you see, through curl||o endereço que vê, através do curl]]")}
{line("[[When you choose an online theme, or install a language server||Ao escolher um tema online ou instalar um servidor de linguagem]]", "[[where it comes from||o sítio de onde vem]]")}
{line("[[When you use the optional Agents panel||Ao usar o painel opcional Agentes]]", "[[what the opencode you installed connects to||aquilo a que se liga o opencode que instalou]]")}
</ol>
<p class="foot">[[Programs you run from it, such as a compiler or a language server, can connect on their own.||Os programas que executa a partir dele, como um compilador ou um servidor de linguagem, podem ligar-se por si.]] <a href="{DOC}PRIVACY.md">PRIVACY.md</a> [[lists every file it reads and writes.||indica todos os ficheiros que lê e escreve.]]</p>"""

safety = "".join([
    "<h2 class=t>[[Careful with your work||Cuidado com o seu trabalho]]</h2>",
    row("[[Look before you trust||Ver antes de confiar]]",
        "[[See what a folder can run, with its file and line, before anything in it does: hooks, build scripts, install scripts, agents' settings. Characters that hide are written out.||Veja o que uma pasta pode executar, com o ficheiro e a linha, antes que algo nela o faça: hooks, scripts de compilação e de instalação, definições de agentes. Os caracteres escondidos aparecem por extenso.]] <em>[[In the next release.||Na próxima versão.]]</em>",
        picture("can-run.png", 950, 577, "[[A list of what a folder can run: a build script, a task that runs on opening, a Git setting, a hook and an install script.||Uma lista do que uma pasta pode executar: um script de compilação, uma tarefa que corre ao abrir, uma definição do Git, um hook e um script de instalação.]]")),
    '<div class="parts">',
    part("[[Saving survives a crash||Guardar resiste a falhas]]", "[[The new text is kept until the file is whole, and offered back on the next start.||O texto novo é mantido até o ficheiro estar completo e é oferecido no arranque seguinte.]]"),
    part("[[Undo for files||Desfazer nos ficheiros]]", "[[Moves, renames and deletes come back, and nothing is written over. In the next release.||Mover, mudar o nome e apagar podem ser desfeitos, e nada é substituído. Na próxima versão.]]"),
    part("[[Safer pastes||Colar com segurança]]", "[[A terminal asks before lines that would run by themselves, or characters that don't show.||O terminal pergunta antes de colar linhas que correriam sozinhas ou caracteres que não se veem.]]"),
    "</div>",
])

FEATURES = (
    ("code", "[[Code||Código]]", (
        "[[Completion, problems, rename and go to definition from language servers||Preenchimento, problemas, mudança de nomes e ir para a definição, dos servidores de linguagem]]",
        "[[Macros saved as readable text, undone in one step||Macros guardadas como texto legível, desfeitas de uma só vez]]",
        "[[Structural selection and edits, several cursors, snippets, Emmet||Seleção e edição estrutural, vários cursores, snippets, Emmet]]",
        "[[Vim and Helix modes||Modos Vim e Helix]]"), "macros.png", 897, 392,
        "[[The command palette with the macro commands.||A paleta de comandos com os comandos de macros.]]"),
    ("run", "[[Run and debug||Executar]]", (
        "[[A run button that knows the project, and says why when it can't||Um botão que conhece o projeto e diz porquê quando não pode]]",
        "[[Tests, coverage, flaky tests and run history||Testes, cobertura, testes instáveis e histórico]]",
        "[[Breakpoints and logpoints through CodeLLDB, debugpy, Delve, js-debug and gdb||Pontos de paragem e de registo com CodeLLDB, debugpy, Delve, js-debug e gdb]]",
        "[[Mutation, property-based and fuzz tests with the tools you have||Testes de mutação, de propriedades e de fuzzing com as suas ferramentas]]"), "", 0, 0, ""),
    ("git", "Git", (
        "[[Single lines staged, graph, interactive rebase, worktrees||Linhas preparadas uma a uma, grafo, rebase interativo, worktrees]]",
        "[[Merge conflicts side by side||Conflitos lado a lado]]",
        "[[A question before debug prints are committed||Uma pergunta antes de confirmar impressões de depuração]]",
        "[[Reviews with comments, kept on your computer||Revisões com comentários, guardadas no seu computador]]"), "commit.png", 424, 294,
        "[[The question: Commit these too?||A pergunta, em inglês: Commit these too?]]"),
    ("project", "[[Understand||Compreender]]", (
        "[[UML, sequence and data flow diagrams from the code||Diagramas UML, de sequência e de fluxo de dados a partir do código]]",
        "[[Dependencies, cycles and your own architecture rules||Dependências, ciclos e as suas regras de arquitetura]]",
        "[[Duplicates, complexity, unused code and technical debt||Duplicados, complexidade, código sem uso e dívida técnica]]",
        "[[What a change touches, and which tests reach it||O que uma alteração afeta e que testes a alcançam]]"), "", 0, 0, ""),
    ("data", "[[Data and web||Dados e web]]", (
        "[[SQLite, PostgreSQL, MySQL, SQL Server, MongoDB and Redis||SQLite, PostgreSQL, MySQL, SQL Server, MongoDB e Redis]]",
        "[[CSV, Parquet and NumPy as tables and charts||CSV, Parquet e NumPy em tabelas e gráficos]]",
        "[[HTTP, GraphQL and WebSocket, with checks on the answers||HTTP, GraphQL e WebSocket, com verificação das respostas]]",
        "[[Live previews, and Markdown with math||Pré-visualização ao vivo e Markdown com matemática]]"), "", 0, 0, ""),
    ("yours", "[[Yours||Ao seu gosto]]", (
        "[[VS Code themes, snippets, keys and languages||Temas, snippets, teclas e linguagens do VS Code]]",
        "[[Any code font, zoom, ligatures, three layouts||Qualquer tipo de letra, ampliação, ligaduras, três disposições]]",
        "[[Extensions in WebAssembly, with only the rights you grant||Extensões em WebAssembly, só com os direitos que conceder]]",
        "[[Larger features come as packs: install what you use||As funcionalidades maiores vêm em pacotes: instale as que usa]]"), "", 0, 0, ""),
)


def feature_tabs():
    boxes = "".join(
        f'<input type="radio" name="feature" id="f-{i}"{" checked" if n == 0 else ""}><label for="f-{i}">{t}</label>'
        for n, (i, t, *_r) in enumerate(FEATURES)
    )
    panels = ""
    for i, t, items, src, w, h, alt in FEATURES:
        pic = picture(src, w, h, alt) if src else ""
        li = "".join(f"<li>{x}</li>" for x in items)
        panels += f'<div class="panel{" pic" if src else ""}" data-f="{i}"><div><h3>{t}</h3><ul>{li}</ul></div>{pic}</div>'
    return f'<div class="ftabs"><div class="fbar">{boxes}</div>{panels}</div>'


features = "".join([
    "<h2 class=t>[[What's inside||O que traz]]</h2>",
    "<p class=lead>[[Language servers, debuggers and databases are the ones you already have. Coiman brings them together.||Os servidores de linguagem, depuradores e bases de dados são os que já tem. O Coiman junta-os.]]</p>",
    feature_tabs(),
    f'<p style="margin-top:22px"><a href="{DOC}docs/FEATURES.md">[[Every feature, one by one||Todas as funcionalidades, uma a uma]]</a></p>',
])

download = f"""<h2 class="t">[[Download||Transferir]]</h2>
<p class="lead">[[Free and open source, under the MIT licence.||Gratuito e de código aberto, com a licença MIT.]]</p>
<div class="get"><div><h3>Windows</h3>
<p>[[The <a href="{GH}/releases/latest">setup program or zip</a>, for 64-bit Windows. No administrator rights needed. Or with Scoop:||O <a href="{GH}/releases/latest">programa de instalação ou o zip</a>, para Windows de 64 bits. Não precisa de direitos de administrador. Ou com o Scoop:]]</p>
<pre tabindex="0"><code><span class="ps">&gt; </span>scoop install {GH}/releases/latest/download/coiman-ide.json</code></pre></div>
<div><h3>Linux</h3>
<p>[[deb, rpm, AppImage, Flatpak, Snap and tar.gz, for x86_64 and ARM64. On Debian, Ubuntu and Mint, with updates:||deb, rpm, AppImage, Flatpak, Snap e tar.gz, para x86_64 e ARM64. No Debian, Ubuntu e Mint, com atualizações:]]</p>
<pre tabindex="0"><code><span class="ps">$ </span>sudo curl -fsSLo /usr/share/keyrings/coiman-ide.asc https://manuelcoimbra.github.io/coiman-ide/coiman-ide.asc
<span class="ps">$ </span>sudo curl -fsSLo /etc/apt/sources.list.d/coiman-ide.sources https://manuelcoimbra.github.io/coiman-ide/coiman-ide.sources
<span class="ps">$ </span>sudo apt update
<span class="ps">$ </span>sudo apt install coiman-ide</code></pre>
<p><a href="{DOC}docs/INSTALL-LINUX.md">[[Fedora, openSUSE, Arch and the others||Fedora, openSUSE, Arch e as outras]]</a></p></div></div>"""

roadmap = f"""<h2 class="t">[[Where it stands, and what comes next||Em que ponto está e o que se segue]]</h2>
<p class="lead">[[Coiman is at 0.9. It is used and tested most on Windows. The Linux packages are built and installed by the release's own checks, but fewer people have tried them by hand. There is no macOS release. The dates are guesses, looked at again at each release.||O Coiman está na versão 0.9. É mais usado e testado no Windows. Os pacotes para Linux são criados e instalados pelos testes de cada versão, mas menos pessoas os experimentaram. Não há versão para macOS. As datas são estimativas, revistas em cada versão.]]</p>
<div class="wide"><table class="plan"><thead><tr><th scope=col>[[Version||Versão]]</th><th scope=col>[[What||O quê]]</th><th scope=col>[[Expected||Previsão]]</th></tr></thead><tbody>
{step("0.9.1", "[[Safety of files and projects||Segurança dos ficheiros e projetos]]", "[[December 2026||dezembro de 2026]]")}
{step("0.10", "[[Is everything the project needs here, and has it changed||Se está cá tudo o que o projeto precisa, e se mudou]]", "[[January 2027||janeiro de 2027]]")}
{step("0.11", "[[Reading and checking changes||Ler e verificar alterações]]", "[[February 2027||fevereiro de 2027]]")}
{step("0.12", "[[Tab groups, undo as a tree, settings per project||Grupos de separadores, desfazer em árvore, definições por projeto]]", "[[March 2027||março de 2027]]")}
{step("0.13", "[[Access, and the interface in other languages||Acessibilidade e a interface noutras línguas]]", "[[April 2027||abril de 2027]]")}
{step("0.14", "[[Code converted between languages||Converter código entre linguagens]]", "[[May 2027||maio de 2027]]")}
{step("0.15", "[[Scripts, API changes, translations, assembly||Scripts, alterações de API, traduções, assembly]]", "[[June 2027||junho de 2027]]")}
{step("1.0", "[[No known loss of data, tried on real Linux machines||Sem perdas de dados conhecidas, experimentado em máquinas Linux reais]]", "[[July 2027||julho de 2027]]")}
</tbody></table></div>
<p style="margin-top:18px"><a href="{DOC}docs/ROADMAP.md">[[The whole roadmap||O plano completo]]</a>. [[Have a Mac, a board, a screen reader or another thing we don't?||Tem um Mac, uma placa, um leitor de ecrã ou outra coisa que não temos?]] <a href="{DOC}docs/HELP-WANTED.md">[[You can help without writing code||Pode ajudar sem escrever código]]</a>.</p>"""

thanks = f"""<h2 class="t">[[Thanks||Agradecimentos]]</h2><ul class="thanks">
<li><a href="https://github.com/probonopd">probonopd</a>, [[creator of AppImage, for adding Coiman to the AppImageHub and for the review that came with it.||criador do AppImage, por juntar o Coiman ao AppImageHub e pela revisão que o acompanhou.]]</li>
<li><a href="https://github.com/MostafaXS1">MostafaXS1</a>, [[for the Android build, and for much of the work on editing and VS Code extensions.||pela versão Android e por muito do trabalho na edição e nas extensões do VS Code.]]</li>
<li><a href="https://github.com/miguel04685/kodemo">Kodemo</a>, [[by miguel04685, for some ideas now on the roadmap, this site's among them.||de miguel04685, por algumas ideias agora no plano, entre elas a deste sítio.]]</li></ul>"""

THEMES = '<fieldset class="themes"><legend>[[Theme||Tema]]</legend>' + "".join(
    f'<label><input type="radio" name="theme" id="t-{i}" value="{i}"{" checked" if i == "dark" else ""}>{n}'
    f'<b aria-hidden="true" style="background:linear-gradient(90deg,{a} 55%,{b} 55%)"></b></label>'
    for i, n, a, b in (
        ("dark", "Coiman Dark", "#0e1a33", "#4c9bff"),
        ("light", "[[Light||Claro]]", "#ffffff", "#1560c9"),
        ("forest", "[[Forest||Floresta]]", "#11201b", "#6fd1a0"),
        ("dusk", "[[Dusk||Crepúsculo]]", "#211a2d", "#ff9e80"),
        ("contrast", "[[High contrast||Alto contraste]]", "#000000", "#66c2ff"),
    )
) + "</fieldset>"

TREE = f"""<nav class="tree" aria-label="[[Page||Página]]"><h2>[[Project||Projeto]]</h2><ul>
{links(("welcome", "[[welcome.md||bemvindo.md]]"), ("privacy", "[[connections.toml||ligacoes.toml]]"))}
<li><span>{FOLDER}src</span><ul>{links(("sample", "file_undo.rs"), ("safety", "[[safety.rs||seguranca.rs]]"), ("features", "[[features.rs||funcoes.rs]]"))}</ul></li>
{links(("download", "[[install.sh||instalar.sh]]"), ("roadmap", "[[roadmap.md||plano.md]]"), ("thanks", "[[thanks.md||obrigado.md]]"))}
</ul>{THEMES}</nav>"""

GO = "".join(
    f'<li><a href="{h}"{" data-theme=" + h[3:] if h.startswith("#t-") else ""}><span>{n}</span><small>{k}</small></a></li>'
    for h, n, k in [
        ("#welcome", "[[Welcome||Bem-vindo]]", "[[welcome.md||bemvindo.md]]"),
        ("#privacy", "[[Everything it connects to||Tudo a que se liga]]", "[[connections.toml||ligacoes.toml]]"),
        ("#safety", "[[Careful with your work||Cuidado com o seu trabalho]]", "[[safety.rs||seguranca.rs]]"),
        ("#features", "[[What's inside||O que traz]]", "[[features.rs||funcoes.rs]]"),
        ("#download", "[[Download||Transferir]]", "[[install.sh||instalar.sh]]"),
        ("#roadmap", "[[What comes next||O que se segue]]", "[[roadmap.md||plano.md]]"),
        (DOC + "docs/FEATURES.md", "[[Every feature||Todas as funcionalidades]]", "FEATURES.md"),
        (DOC + "PRIVACY.md", "[[Files read and written||Ficheiros lidos e escritos]]", "PRIVACY.md"),
        (DOC + "CHANGELOG.md", "[[Changes in each version||Alterações em cada versão]]", "CHANGELOG.md"),
        (DOC + "docs/INSTALL-LINUX.md", "[[Installing on Linux||Instalar no Linux]]", "INSTALL-LINUX.md"),
        (DOC + "docs/HELP-WANTED.md", "[[Help without writing code||Ajudar sem escrever código]]", "HELP-WANTED.md"),
        (DOC + "docs/ARCHITECTURE.md", "[[How it is built||Como é feito]]", "ARCHITECTURE.md"),
        (GH + "/issues", "[[Problems and ideas||Problemas e ideias]]", "GitHub"),
        ("#t-dark", "Coiman Dark", "[[theme||tema]]"), ("#t-light", "[[Light||Claro]]", "[[theme||tema]]"),
        ("#t-forest", "[[Forest||Floresta]]", "[[theme||tema]]"), ("#t-dusk", "[[Dusk||Crepúsculo]]", "[[theme||tema]]"),
        ("#t-contrast", "[[High contrast||Alto contraste]]", "[[theme||tema]]"),
    ]
)

PAGE = f"""<!doctype html>
<html lang="[[en||pt-PT]]"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Coiman IDE</title>
<meta name="description" content="[[An IDE written in Rust that opens no connection unless you ask for one.||Um IDE escrito em Rust que não abre nenhuma ligação sem que o peça.]]">
<link rel="icon" href="@coiman.svg" type="image/svg+xml"><link rel="stylesheet" href="@style.css">
<link rel="alternate" hreflang="en" href="@./"><link rel="alternate" hreflang="pt" href="@pt/">
</head><body><!-- Written by site/make.py. Nothing is loaded from elsewhere; the one script, theme.js, is the search and remembers the theme in this browser. -->
<a class="skip" href="#welcome">[[Skip to the page||Saltar para a página]]</a>
<header class="bar"><a class="name" href="#welcome">{LOGO}Coiman IDE</a>
<button class="find" type="button" hidden>{GLASS}[[Search this page and the documents||Procurar nesta página e nos documentos]]<kbd>Ctrl+K</kbd></button>
<a class="find nojs" href="{DOC}docs/FEATURES.md">{GLASS}[[Every feature, one by one||Todas as funcionalidades]]</a>
<a class="run" href="{GH}/releases/latest">{PLAY}[[Download||Transferir]]</a></header>
{opening}{quiet}
<div class="work">{TREE}<main class="main">
{editor("sample", "file_undo.rs", "src › project › file_undo.rs", sample)}
{editor("privacy", "[[connections.toml||ligacoes.toml]]", "[[connections.toml||ligacoes.toml]]", privacy, True)}
{editor("safety", "[[safety.rs||seguranca.rs]]", "src › [[safety.rs||seguranca.rs]]", safety)}
{editor("features", "[[features.rs||funcoes.rs]]", "src › [[features.rs||funcoes.rs]]", features)}
{editor("download", "[[install.sh||instalar.sh]]", "[[install.sh||instalar.sh]]", download)}
{editor("roadmap", "[[roadmap.md||plano.md]]", "[[roadmap.md||plano.md]]", roadmap)}
{editor("thanks", "[[thanks.md||obrigado.md]]", "[[thanks.md||obrigado.md]]", thanks)}
</main></div>
<dialog class="palette" aria-label="[[Search||Procurar]]"><div>{GLASS}<input type="text" aria-label="[[Search||Procurar]]" placeholder="[[Go to a part, a document or a theme||Ir para uma parte, um documento ou um tema]]" autocomplete="off" spellcheck="false"></div>
<ul>{GO}</ul><p hidden>[[Nothing by that name||Nada com esse nome]]</p></dialog>
<footer class="status"><a href="{GH}">[[Source||Código]]</a><a href="{GH}/issues">[[Problems and ideas||Problemas e ideias]]</a>
<a href="{DOC}CHANGELOG.md">[[Changes||Alterações]]</a><a href="@coiman-ide.asc">[[Signing key||Chave de assinatura]]</a>
<a href="legal.html">[[Legal and privacy||Legal e privacidade]]</a><a href="@coiman-ide.sources">APT</a><a href="@coiman-ide.repo">RPM</a>
<span class="lang"><a href="@./" lang="en" hreflang="en"[[ aria-current="true"||]]>English</a><a href="@pt/" lang="pt" hreflang="pt"[[|| aria-current="true"]]>Português</a></span></footer>
<script src="@theme.js"></script>
</body></html>
"""


MAIL = "manuelfaustino.pereira@gmail.com"
legal = f"""<h1 style="font-size:clamp(2rem,4vw,3rem);max-width:none">[[Legal and privacy||Legal e privacidade]]</h1>
<p class="lead">[[In plain words. Last changed on 29 November 2026.||Em palavras simples. Última alteração em 29 de novembro de 2026.]]</p>
<h2 class="t">[[Who makes Coiman||Quem faz o Coiman]]</h2>
<p>Manuel Pereira. [[Write to||Contacto:]] <a href="mailto:{MAIL}">{MAIL}</a>[[, or open an||, ou abra um]] <a href="{GH}/issues">[[issue on GitHub||pedido no GitHub]]</a>. [[Report security problems privately through||Comunique problemas de segurança em privado através de]] <a href="{GH}/security">[[GitHub's security page||página de segurança do GitHub]]</a>.</p>
<h2 class="t">[[The licence||A licença]]</h2>
<p>[[Coiman IDE is free and open source, under the||O Coiman IDE é gratuito e de código aberto, com a]] <a href="{DOC}LICENSE">[[MIT licence||licença MIT]]</a>[[: you may use it, copy it, change it and pass it on, keeping its notice. It comes without any warranty, as the licence says. There is no account, nothing to pay and no further terms to accept. The libraries and data inside it have licences of their own.||: pode usá-lo, copiá-lo, alterá-lo e distribuí-lo, mantendo o aviso. É fornecido sem qualquer garantia, como diz a licença. Não há conta, nada a pagar, nem mais condições a aceitar. As bibliotecas e os dados incluídos têm as suas próprias licenças.]]</p>
<h2 class="t">[[Privacy of the program||Privacidade do programa]]</h2>
<p>[[It sends nothing about you to anyone.||Não envia nada sobre si a ninguém.]] <a href="{DOC}PRIVACY.md">PRIVACY.md</a> [[says every file it reads and writes, and every time it can connect.||indica todos os ficheiros que lê e escreve e todas as vezes em que se pode ligar.]]</p>
<h2 class="t">[[Privacy of this site||Privacidade deste sítio]]</h2>
<p>[[No cookies, no counters, no advertising, and nothing loaded from elsewhere. The theme you choose is kept in your own browser and sent to no one. The site is hosted by GitHub Pages: GitHub receives your IP address when you open it, as any host does, and may keep it for security||Sem cookies, contadores ou publicidade, e nada é carregado de outros sítios. O tema que escolhe fica no seu navegador e não é enviado a ninguém. O sítio está alojado no GitHub Pages: o GitHub recebe o seu endereço IP quando o abre, como qualquer alojamento, e pode guardá-lo por segurança]] (<a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">[[GitHub's privacy statement||declaração de privacidade do GitHub, em inglês]]</a>). [[If you write to the address above, your message is used only to answer you.||Se escrever para o endereço acima, a mensagem serve apenas para lhe responder.]]</p>
<h2 class="t">[[Names and trademarks||Nomes e marcas]]</h2>
<p>[[Windows, Visual Studio Code, GitHub, Linux, Git, Vim, PostgreSQL, MySQL, MongoDB, Redis, Rust, Python and the other names here belong to their owners. Coiman isn't connected with them or endorsed by them.||Windows, Visual Studio Code, GitHub, Linux, Git, Vim, PostgreSQL, MySQL, MongoDB, Redis, Rust, Python e os outros nomes aqui referidos pertencem aos seus donos. O Coiman não está ligado a eles nem é apoiado por eles.]]</p>
<p style="margin-top:28px"><a href="./">[[Back to the page||Voltar à página]]</a></p>"""
_a, _b = PAGE.index('<header class="bar">'), PAGE.index('<footer class="status">')
LEGAL = (
    PAGE[:_a].replace("<title>Coiman IDE</title>", "<title>[[Legal and privacy||Legal e privacidade]] - Coiman IDE</title>").replace('href="#welcome"', 'href="#legal"')
    .replace('hreflang="en" href="@./"', 'hreflang="en" href="@legal.html"').replace('hreflang="pt" href="@pt/"', 'hreflang="pt" href="@pt/legal.html"')
    + f'<header class="bar"><a class="name" href="./">{LOGO}Coiman IDE</a><a class="run" style="margin-left:auto" href="{GH}/releases/latest">{PLAY}[[Download||Transferir]]</a></header>'
    + '<main class="main" style="max-width:860px;margin:10px auto;padding:0 10px">' + editor("legal", "legal.md", "legal.md", legal) + "</main><div hidden>" + THEMES + "</div>"
    + PAGE[_b:].replace('href="@./" lang="en"', 'href="@legal.html" lang="en"').replace('href="@pt/" lang="pt"', 'href="@pt/legal.html" lang="pt"')
)


def in_language(n, base, page=PAGE):
    text = re.sub(r"\[\[(.*?)\|\|(.*?)\]\]", lambda m: m.group(n + 1), page, flags=re.S)
    assert "[[" not in text and "||" not in text, "an unfinished text"
    return re.sub(r'(src|href)="@(?:\./)?', rf'\1="{base}', text).replace('href=""', 'href="./"')


for name, page in (("index.html", PAGE), ("legal.html", LEGAL)):
    (HERE / "pt").mkdir(exist_ok=True)
    (HERE / name).write_text(in_language(0, "", page), encoding="utf-8", newline="\n")
    (HERE / "pt" / name).write_text(in_language(1, "../", page), encoding="utf-8", newline="\n")
