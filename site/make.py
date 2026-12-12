"""Writes the website, in English and Portuguese: python site/make.py, from anywhere.

The site looks and works like Coiman's own window: a title bar, the project tree, tabs, a dock in the
status bar, and sheets that open over the code. Each page is a file in the tree, and a page of its own,
so the site is whole without its script; with it, pages open as tabs without loading the window again.

Each text here is written as [[English||Português]]. The documents in the repository (FEATURES.md,
CHANGELOG.md and the others) become pages when the site is built: one source, so the site and GitHub
never disagree. They are in English, with the sections translated so far (docs/pt) in Portuguese on
that side.
"""
import hashlib
import html
import json
import posixpath
import re
from pathlib import Path

HERE = Path(__file__).parent
ROOT = HERE.parent
VERSION = re.search(r'^version = "([^"]+)"', (ROOT / "crates/coiman-ide/Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
GH = "https://github.com/ManuelCoimbra/coiman-ide"
DOC = GH + "/blob/main/"
MAIL = "manuelfaustino.pereira@gmail.com"


def icon(path, cls="i"):
    return f'<svg class="{cls}" viewBox="0 0 24 24" aria-hidden="true">{path}</svg>'


FILE = icon('<path d="M6 3h8l4 4v14H6zM14 3v4h4"/>')
FOLDER = icon('<path d="M3 6h6l2 2h10v11H3z"/>')
PLAY = icon('<path d="M7 4l13 8-13 8z"/>', "i play")
GLASS = icon('<circle cx="11" cy="11" r="7"/><path d="M16 16l5 5"/>')
GEAR = icon('<circle cx="12" cy="12" r="3.2"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>')
CHEV = icon('<path d="M7 10l5 5 5-5"/>', "i chev")
FILES = icon('<path d="M9 3h7l4 4v11H9zM16 3v4h4M5 7v14h11"/>')
BRANCH = icon('<circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="7" r="2"/><path d="M6 7v10M18 9c0 5-12 3-12 8"/>')
PUZZLE = icon('<path d="M9 4h4v3a2 2 0 1 0 4 0V4h3v6h-3a2 2 0 1 0 0 4h3v6h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V4z"/>')
BLOCKS = icon('<path d="M4 10h6v10H4zM10 14h6v6h-6zM14 4h6v6h-6z"/>')
TERM = icon('<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M12 15h5"/>')
WARN = icon('<path d="M12 3l10 18H2zM12 10v5M12 18v.5"/>')
LINES = icon('<path d="M4 6h16M4 10h12M4 14h16M4 18h10"/>')
CLOSE = icon('<path d="M7 7l10 10M17 7L7 17"/>', "i x")
DOWN = icon('<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>')
SHIELD = icon('<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/>')

# assets/icon/coiman.svg, its colours from the theme: the accent, and deep shades of it, as in the app.
LOGO = (
    '<svg class="logo" viewBox="0 0 256 256" aria-hidden="true"><defs><linearGradient id="deep" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" class="top"/><stop offset="1" class="low"/></linearGradient></defs>'
    '<polygon class="hex" points="128,10 230,69 230,187 128,246 26,187 26,69"/>'
    '<path class="c" d="M 178 78 A 66 66 0 1 0 178 178"/>'
    '<circle class="node" cx="178" cy="78" r="20"/><circle class="node" cx="69" cy="128" r="20"/><circle class="node" cx="178" cy="178" r="20"/>'
    '<rect class="ed-out" x="112" y="105" width="46" height="46" rx="5"/><rect class="ed-in" x="123" y="116" width="24" height="24" rx="2"/></svg>'
)


def esc(text):
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


# ---------------------------------------------------------------------------------------------------
# Markdown, enough of GitHub's for the repository's own documents. HTML in them is shown as text.

FENCE = re.compile(r"^(\s*)(`{3,}|~{3,})(.*)$")
HEAD = re.compile(r"^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$")
LIST = re.compile(r"^( *)([-*+]|\d+[.)])( +|$)")
RULE = re.compile(r"^ {0,3}([-*_])(\s*\1){2,}\s*$")
REFDEF = re.compile(r"^\s*\[[^\]]+\]:\s+\S+\s*$")


def indent(line):
    return len(line) - len(line.lstrip(" "))


class Doc:
    def __init__(self, path, link):
        self.path, self.link = path, link
        self.seen, self.found, self.heading = set(), [], ("", "")
        self.anchors = {}  # a translated heading's English one, whose anchor it keeps

    def slug(self, text):
        s = html.unescape(re.sub(r"<[^>]+>", "", text)).strip()
        s = self.anchors.get(s, s).lower()
        s = re.sub(r"[^\w\- ]", "", s).replace(" ", "-")
        base, n = s, 1
        while s in self.seen:
            s, n = f"{base}-{n}", n + 1
        self.seen.add(s)
        return s


def inline(text, doc):
    kept = []

    def keep(m):
        kept.append(f"<code>{esc(m.group(2).strip() or m.group(2))}</code>")
        return f"\x00{len(kept) - 1}\x00"

    t = re.sub(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", keep, text)
    t = esc(t).replace("&lt;br&gt;", "<br>").replace("&lt;br/&gt;", "<br>")
    t = re.sub(r"!\[([^\]]*)\]\(([^)\s]+)[^)]*\)", lambda m: f'<a href="{doc.link(m[2])}">{m[1] or "picture"}</a>', t)
    t = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: f'<a href="{doc.link(m[2])}">{m[1]}</a>', t)
    t = re.sub(r"&lt;(https?://[^\s&]+)&gt;", r'<a href="\1">\1</a>', t)
    t = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", t)
    t = re.sub(r"(?<![\w*])\*(?![\s*])(.+?)(?<![\s*])\*(?![\w*])", r"<em>\1</em>", t)
    t = re.sub(r"(?<![\w_])_(?![\s_])(.+?)(?<![\s_])_(?![\w_])", r"<em>\1</em>", t)
    t = re.sub(r"~~(.+?)~~", r"<del>\1</del>", t)
    return re.sub(r"\x00(\d+)\x00", lambda m: kept[int(m[1])], t)


def starts_block(line):
    return bool(FENCE.match(line) or HEAD.match(line) or line.lstrip().startswith(">") or RULE.match(line))


def cells(row):
    row = row.strip()
    row = row[1:] if row.startswith("|") else row
    row = row[:-1] if row.endswith("|") and not row.endswith("\\|") else row
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", row)]


def blocks(lines, doc):
    out, i, n = [], 0, len(lines)
    while i < n:
        line = lines[i]
        if not line.strip() or REFDEF.match(line):
            i += 1
            continue
        m = FENCE.match(line)
        if m:
            fence, body, i = m[2], [], i + 1
            while i < n and not lines[i].strip().startswith(fence):
                body.append(lines[i][len(m[1]):] if lines[i][: len(m[1])].strip() == "" else lines[i].lstrip())
                i += 1
            out.append(f"<pre><code>{esc(chr(10).join(body))}</code></pre>")
            i += 1
            continue
        m = HEAD.match(line)
        if m:
            level, text = len(m[1]), inline(m[2], doc)
            anchor = doc.slug(text)
            out.append(f'<h{level} id="{anchor}">{text}</h{level}>')
            plain = html.unescape(re.sub(r"<[^>]+>", "", text))
            if level > 1:
                doc.found.append((plain, anchor))
                doc.heading = (plain, anchor)
            i += 1
            continue
        if RULE.match(line):
            out.append("<hr>")
            i += 1
            continue
        if line.lstrip().startswith("|") and i + 1 < n and re.match(r"^\s*\|?\s*:?-{2,}", lines[i + 1]):
            head, i = cells(line), i + 2
            rows = []
            while i < n and lines[i].lstrip().startswith("|"):
                rows.append(cells(lines[i]))
                i += 1
            th = "".join(f"<th>{inline(c, doc)}</th>" for c in head)
            tb = "".join("<tr>" + "".join(f"<td>{inline(c, doc)}</td>" for c in r) + "</tr>" for r in rows)
            out.append(f'<div class="wide"><table><thead><tr>{th}</tr></thead><tbody>{tb}</tbody></table></div>')
            continue
        if line.lstrip().startswith(">"):
            inner = []
            while i < n and lines[i].lstrip().startswith(">"):
                inner.append(re.sub(r"^\s*> ?", "", lines[i]))
                i += 1
            out.append(f"<blockquote>{blocks(inner, doc)}</blockquote>")
            continue
        m = LIST.match(line)
        if m:
            i = a_list(lines, i, doc, out)
            continue
        para = []
        while i < n and lines[i].strip() and not starts_block(lines[i]) and not REFDEF.match(lines[i]):
            mm = LIST.match(lines[i])
            if para and mm and (not mm[2][0].isdigit() or mm[2][:-1] == "1"):
                break
            para.append(lines[i].strip())
            i += 1
        out.append(f"<p>{inline(' '.join(para), doc)}</p>")
    return "".join(out)


def a_list(lines, i, doc, out):
    n, first = len(lines), LIST.match(lines[i])
    base, ordered = len(first[1]), first[2][0].isdigit()
    items = []
    while i < n:
        m = LIST.match(lines[i])
        if not m or len(m[1]) != base or m[2][0].isdigit() != ordered:
            break
        col = len(m[0]) if m[3] else len(m[0]) + 1
        item, tight, i = [lines[i][len(m[0]):]], True, i + 1
        while i < n:
            x = lines[i]
            if not x.strip():
                j = i
                while j < n and not lines[j].strip():
                    j += 1
                if j < n and indent(lines[j]) >= col and not (LIST.match(lines[j]) and indent(lines[j]) <= base):
                    item += [""] * (j - i)
                    tight, i = False, j
                    continue
                break
            if indent(x) <= base and (LIST.match(x) or starts_block(x)):
                break
            if indent(x) < col and not LIST.match(x) and not item[-1].strip():
                break
            item.append(x[min(indent(x), col):] if indent(x) >= col or LIST.match(x) else x.strip())
            i += 1
        items.append((item, tight))
        j = i
        while j < n and not lines[j].strip():
            j += 1
        mm = LIST.match(lines[j]) if j < n else None
        if mm and len(mm[1]) == base and mm[2][0].isdigit() == ordered:
            i = j
    parts = []
    for item, tight in items:
        inner = blocks(item, doc)
        if tight:
            inner = re.sub(r"^<p>(.*?)</p>", r"\1", inner, count=1, flags=re.S)
        bold = re.match(r"\*\*(.+?)\*\*", item[0].strip())
        anchor = ""
        if bold and not ordered:
            name = html.unescape(re.sub(r"<[^>]+>", "", inline(bold[1], doc))).rstrip(".:")
            a = doc.slug("i-" + name)
            anchor = f' id="{a}"'
            doc.found.append((name, a))
        parts.append(f"<li{anchor}>{inner}</li>")
    start = int(first[2][:-1]) if ordered else 1
    tag = "ol" if ordered else "ul"
    out.append(f"<{tag}{f' start={start}' if ordered and start != 1 else ''}>{''.join(parts)}</{tag}>")
    return i


# ---------------------------------------------------------------------------------------------------
# The documents that become pages: path in the repository, page, its name in the tree.

DOCS = (
    ("docs/ARCHITECTURE.md", "docs/architecture.html"),
    ("docs/FEATURES.md", "docs/features.html"),
    ("docs/HELP-WANTED.md", "docs/help-wanted.html"),
    ("docs/INSTALL-LINUX.md", "docs/install-linux.html"),
    ("docs/ROADMAP.md", "docs/roadmap.html"),
    ("CHANGELOG.md", "changelog.html"),
    ("PRIVACY.md", "privacy.html"),
)
PAGE_OF = dict(DOCS)


def linker(source, page):
    def link(url):
        if re.match(r"^[a-z]+:", url) or url.startswith("#"):
            return url
        path, _, anchor = url.partition("#")
        target = posixpath.normpath(posixpath.join(posixpath.dirname(source), path))
        if target in PAGE_OF:
            href = posixpath.relpath(PAGE_OF[target], posixpath.dirname(page) or ".")
            return href + ("#" + anchor if anchor else "")
        return DOC + target + ("#" + anchor if anchor else "")
    return link


def read(path):
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def sections(text):
    """A document cut before each `## ` and `### ` heading: [(heading, text)], the top of it under "(top)"."""
    parts = re.split(r"(?m)^(?=###? )", text)
    return [(m[1].strip() if (m := re.match(r"###? (.*)", p)) else "(top)", p) for p in parts]


def portuguese(source):
    """The sections of a document translated in docs/pt: {English heading: (mark, text)}."""
    path = ROOT / "docs/pt" / posixpath.basename(source)
    if not path.exists():
        return {}
    found = re.split(r"(?m)^<!-- en: (.+?) \| (\w+) -->\n", read(path))
    return {found[i]: (found[i + 1], found[i + 2]) for i in range(1, len(found), 3)}


def markdown(source, page, pt=False):
    doc = Doc(source, linker(source, page))
    text = read(ROOT / source)
    ours = portuguese(source) if pt else {}
    if not ours:
        return blocks(text.split("\n"), doc), doc
    out, english = [], ""
    for heading, part in sections(text):
        if heading not in ours:
            english += part
            continue
        if english:
            out.append(f'<div lang="en">{blocks(english.split(chr(10)), doc)}</div>')
            english = ""
        mark, translated = ours.pop(heading)
        if heading != "(top)":
            doc.anchors[re.match(r"###? (.*)", translated)[1].strip()] = heading
        body = blocks(translated.split("\n"), doc)
        now = hashlib.sha256(part.strip().encode()).hexdigest()[:12]
        if mark != now:
            print(f"docs/pt/{posixpath.basename(source)}: \"{heading}\" changed in English since; when translated: {now}")
            body = re.sub(r"(</h[123]>)", r'\1<p class="en-only">O texto em inglês desta secção mudou depois de ser traduzido.</p>', body, count=1)
        out.append(body)
    if english:
        out.append(f'<div lang="en">{blocks(english.split(chr(10)), doc)}</div>')
    assert not ours, f"docs/pt/{posixpath.basename(source)}: no such section in English: {list(ours)}"
    return "".join(out), doc


# ---------------------------------------------------------------------------------------------------
# The site's own pages.

def h2(anchor, text):
    return f'<h2 id="{anchor}">{text}</h2>'


def line(when, what, none=False):
    return f'<li><b>{when}</b><{"span class=no" if none else "i"}>{what}</{"span" if none else "i"}></li>'


def picture(src, w, h, alt, caption=""):
    cap = f"<figcaption>{caption}</figcaption>" if caption else ""
    return f'<figure><img src="@{src}" width="{w}" height="{h}" loading="lazy" alt="{alt}">{cap}</figure>'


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
    out, at = [], 0
    for m in token.finditer(code):
        out.append(esc(code[at : m.start()]))
        k = next(k for k in range(5) if m.group(k + 1))
        out.append(f'<span class="{names[k]}">{esc(m.group(0))}</span>')
        at = m.end()
    out.append(esc(code[at:]))
    return "".join(out).split("\n")


def code_view(rows, hint):
    first = f'<span class="blame">{hint}</span>'
    return '<ol class="lines">' + "".join(
        f'<li{" class=cur" if n == 0 else ""}>{row or " "}{first if n == 0 else ""}</li>' for n, row in enumerate(rows)
    ) + "</ol>"


def card(href, ico, title, text, key=""):
    k = f"<kbd>{key}</kbd>" if key else ""
    return f'<a class="card" href="{href}"><span class="ci">{ico}</span>{k}<b>{title}</b><small>{text}</small></a>'


def hush(when):
    return f'<p class="hush"><span>{when}</span> <b>[[nothing.||nada.]]</b></p>'


def words(en, pt):
    def one(t):
        return " ".join(f'<span class="w" style="--i:{n}"><span>{w}</span></span>' for n, w in enumerate(t.split()))
    return f"[[{one(en)}||{one(pt)}]]"


welcome = f"""<div class="hello">{LOGO}<div><h1>{words("Your code stays on your computer.", "O seu código fica no seu computador.")}</h1>
<p>[[Coiman IDE. A whole IDE written in Rust, without Electron. It opens no connection unless you ask for one.||Coiman IDE. Um IDE completo, escrito em Rust e sem Electron. Não abre nenhuma ligação sem que o peça.]]</p></div></div>
<p class="label">[[Start||Começar]]</p>
<div class="cards">
{card(GH + "/releases/latest", DOWN, "[[Download||Transferir]]", "[[Windows and Linux; macOS next||Windows e Linux; macOS a seguir]]")}
{card("~install.html", TERM, "[[Every way to install||Todas as formas de instalar]]", "[[Scoop, APT, RPM, Flatpak, Snap||Scoop, APT, RPM, Flatpak, Snap]]")}
{card("~connections.html", SHIELD, "[[What it connects to||A que se liga]]", "[[The whole list, and when||A lista completa, e quando]]")}
{card("~docs/features.html", FILES, "[[Every feature||Todas as funcionalidades]]", "[[Area by area, from the repository||Área a área, do repositório]]")}
{card("~sample/src-main-rs.html", PLAY, "[[Try the editor||Experimentar o editor]]", "[[A small Rust project to change, here||Um pequeno projeto Rust para alterar, aqui]]")}
</div>
<p class="hints"><span>[[Search anything||Procurar tudo]] <kbd>Ctrl+K</kbd></span><span>[[Search, as in the app||Procurar, como na aplicação]] <kbd>Shift Shift</kbd></span>
<span>[[Install commands: the terminal in the dock||Comandos de instalação: o terminal na dock]]</span><span>[[Layouts and themes: the gear at the top||Disposições e temas: a roda dentada em cima]]</span></p>
<figure class="shot"><img src="@main.png" width="1920" height="1032" alt="[[Coiman IDE with a Rust file open: the project tree on the left, the code, and the dock at the bottom.||O Coiman IDE com um ficheiro Rust aberto: a árvore do projeto à esquerda, o código e a dock em baixo.]]">
<figcaption>[[This is the app. The page around it is made to work the same way: open files from the tree, switch tabs, and open sheets from the dock.||Esta é a aplicação. A página à volta funciona da mesma maneira: abra ficheiros na árvore, mude de separador e abra folhas a partir da dock.]]</figcaption></figure>
{h2("quiet", "[[What it connects to||A que se liga]]")}
<div class="quiet">{hush("[[When it starts, it connects to||Ao iniciar, liga-se a]]")}{hush("[[While you type,||Enquanto escreve,]]")}{hush("[[To look for updates,||Para procurar atualizações,]]")}</div>
<ul class="facts"><li><b>0</b> [[connections when it starts||ligações ao iniciar]]</li><li><b>MIT</b> [[free and open source||gratuito e de código aberto]]</li><li><b>{VERSION}</b> [[the latest version||a versão mais recente]]</li><li><b>Rust</b> [[no Electron, no web engine||sem Electron, sem motor web]]</li></ul>
{h2("thanks", "[[Thanks||Agradecimentos]]")}<ul class="thanks">
<li><a href="https://github.com/probonopd">probonopd</a>, [[creator of AppImage, for adding Coiman to the AppImageHub and for the review that came with it.||criador do AppImage, por juntar o Coiman ao AppImageHub e pela revisão que o acompanhou.]]</li>
<li><a href="https://github.com/MostafaXS1">MostafaXS1</a>, [[for the Android build, and for much of the work on editing and VS Code extensions.||pela versão Android e por muito do trabalho na edição e nas extensões do VS Code.]]</li>
<li><a href="https://github.com/miguel04685/kodemo">Kodemo</a>, [[by miguel04685, for some ideas now on the roadmap, this site's among them.||de miguel04685, por algumas ideias agora no plano, entre elas a deste sítio.]]</li></ul>"""

NOTHING = '[["nothing"||"nada"]]'
connections = f"""<ol class="toml">
<li class="rem"><b>[[# Everything Coiman connects to. No account, no telemetry, no built-in AI.||# Tudo a que o Coiman se liga. Sem conta, sem telemetria, sem IA incluída.]]</b></li>
<li class="rem"><b>[[# This is the whole list.||# Esta é a lista completa.]]</b></li><li class="gap"></li>
{line("[[When it starts||Ao iniciar]]", NOTHING, True)}
{line("[[While you type||Enquanto escreve]]", NOTHING, True)}
{line("[[To look for updates||Para procurar atualizações]]", NOTHING, True)}
{line("[[When you push, pull or fetch||Ao fazer push, pull ou fetch]]", "[[your Git server, through Git||o seu servidor Git, através do Git]]")}
{line("[[When you send a request||Ao enviar um pedido]]", "[[the address you see, through curl||o endereço que vê, através do curl]]")}
{line("[[When you load a picture in a document||Ao carregar uma imagem num documento]]", "[[the address you see, through curl||o endereço que vê, através do curl]]")}
{line("[[When you choose an online theme, or install a language server||Ao escolher um tema online ou instalar um servidor de linguagem]]", "[[where it comes from||o sítio de onde vem]]")}
{line("[[When you use the optional Agents panel||Ao usar o painel opcional Agentes]]", "[[what the opencode you installed connects to||aquilo a que se liga o opencode que instalou]]")}
</ol>
<p class="foot">[[Programs you run from it, such as a compiler or a language server, can connect on their own.||Os programas que executa a partir dele, como um compilador ou um servidor de linguagem, podem ligar-se por si.]] <a href="~privacy.html">PRIVACY.md</a> [[lists every file it reads and writes.||indica todos os ficheiros que lê e escreve.]]</p>"""

file_undo = code_view(colored(CODE), "[[Coiman's own code, shortened: the part that puts moved files back||O código do próprio Coiman, abreviado: a parte que põe de volta os ficheiros movidos]]")


def row(title, text, pic=""):
    return f'<div class="row"><div><h3>{title}</h3><p>{text}</p></div>{pic}</div>'


def part(title, text):
    return f"<div><h3>{title}</h3><p>{text}</p></div>"


safety = "".join([
    "<h1>[[Careful with your work||Cuidado com o seu trabalho]]</h1>",
    row("[[Look before you trust||Ver antes de confiar]]",
        "[[See what a folder can run, with its file and line, before anything in it does: hooks, build scripts, install scripts, agents' settings. Characters that hide are written out.||Veja o que uma pasta pode executar, com o ficheiro e a linha, antes que algo nela o faça: hooks, scripts de compilação e de instalação, definições de agentes. Os caracteres escondidos aparecem por extenso.]] <em>[[In the next release.||Na próxima versão.]]</em>",
        picture("can-run.png", 950, 577, "[[A list of what a folder can run: a build script, a task that runs on opening, a Git setting, a hook and an install script.||Uma lista do que uma pasta pode executar: um script de compilação, uma tarefa que corre ao abrir, uma definição do Git, um hook e um script de instalação.]]")),
    '<div class="parts">',
    part("[[Saving survives a crash||Guardar resiste a falhas]]", "[[The new text is kept until the file is whole, and offered back on the next start.||O texto novo é mantido até o ficheiro estar completo e é oferecido no arranque seguinte.]]"),
    part("[[Undo for files||Desfazer nos ficheiros]]", "[[Moves, renames and deletes come back, and nothing is written over. In the next release.||Mover, mudar o nome e apagar podem ser desfeitos, e nada é substituído. Na próxima versão.]]"),
    part("[[Work that stopped half way||Trabalho interrompido a meio]]", "[[A copy, a move or a replace cut short by a crash is shown on the next start, to finish or put back. In the next release.||Uma cópia, uma deslocação ou uma substituição interrompida por uma falha aparece no arranque seguinte, para terminar ou desfazer. Na próxima versão.]]"),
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
        "[[Live previews, and Markdown with math and diagrams||Pré-visualização ao vivo e Markdown com matemática e diagramas]]"), "", 0, 0, ""),
    ("yours", "[[Yours||Ao seu gosto]]", (
        "[[VS Code themes, snippets, keys and languages||Temas, snippets, teclas e linguagens do VS Code]]",
        "[[Any code font, zoom, ligatures, three layouts||Qualquer tipo de letra, ampliação, ligaduras, três disposições]]",
        "[[Window buttons, tab shapes, scroll bars, cursor and density, each your way||Botões da janela, forma dos separadores, barras de deslocamento, cursor e densidade, à sua maneira]]",
        "[[Extensions in WebAssembly, with only the rights you grant||Extensões em WebAssembly, só com os direitos que conceder]]"), "", 0, 0, ""),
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
    "<h1>[[What's inside||O que traz]]</h1>",
    "<p class=lead>[[Language servers, debuggers and databases are the ones you already have. Coiman brings them together.||Os servidores de linguagem, depuradores e bases de dados são os que já tem. O Coiman junta-os.]]</p>",
    feature_tabs(),
    '<p class="further"><a href="~docs/features.html">[[Every feature, one by one: FEATURES.md||Todas as funcionalidades, uma a uma: FEATURES.md]]</a></p>',
])

SCOOP = f"scoop install {GH}/releases/latest/download/coiman-ide.json"
APT = """sudo curl -fsSLo /usr/share/keyrings/coiman-ide.asc https://manuelcoimbra.github.io/coiman-ide/coiman-ide.asc
sudo curl -fsSLo /etc/apt/sources.list.d/coiman-ide.sources https://manuelcoimbra.github.io/coiman-ide/coiman-ide.sources
sudo apt update
sudo apt install coiman-ide"""


def shell_lines(prompt, text):
    return "\n".join(f'<span class="ps">{prompt}</span>{esc(x)}' for x in text.split("\n"))


install = f"""<h1>[[Download||Transferir]]</h1>
<p class="lead">[[Free and open source, under the MIT licence.||Gratuito e de código aberto, com a licença MIT.]]</p>
<div class="get"><div>{h2("windows", "Windows")}
<p>[[The <a href="{GH}/releases/latest">setup program or zip</a>, for 64-bit Windows. No administrator rights needed. Or with Scoop:||O <a href="{GH}/releases/latest">programa de instalação ou o zip</a>, para Windows de 64 bits. Não precisa de direitos de administrador. Ou com o Scoop:]]</p>
<pre tabindex="0"><code>{shell_lines("&gt; ", SCOOP)}</code></pre></div>
<div>{h2("linux", "Linux")}
<p>[[deb, rpm, AppImage, Flatpak, Snap and tar.gz, for x86_64 and ARM64. On Debian, Ubuntu and Mint, with updates:||deb, rpm, AppImage, Flatpak, Snap e tar.gz, para x86_64 e ARM64. No Debian, Ubuntu e Mint, com atualizações:]]</p>
<pre tabindex="0"><code>{shell_lines("$ ", APT)}</code></pre>
<p><a href="~docs/install-linux.html">[[Fedora, openSUSE, Arch and the others||Fedora, openSUSE, Arch e as outras]]</a></p></div>
<div>{h2("macos", "macOS")}
<p>[[A disk image for Apple silicon and Intel, macOS 11 or later, comes with each release since 0.10 (<code>coiman-ide-&lt;version&gt;-macos.dmg</code>). It isn't signed by Apple yet, so macOS asks once before opening it. Reports of what doesn't work on a Mac are welcome.||Uma imagem de disco para Apple silicon e Intel, macOS 11 ou posterior, vem em cada versão desde a 0.10 (<code>coiman-ide-&lt;version&gt;-macos.dmg</code>). Ainda não é assinada pela Apple, por isso o macOS pergunta uma vez antes de a abrir. Relatos do que não funciona num Mac são bem-vindos.]]</p></div></div>"""


def step(version, what, when):
    return f"<tr><th scope=row>{version}</th><td>{what}</td><td>{when}</td></tr>"


plan = f"""<h1>[[Where it stands, and what comes next||Em que ponto está e o que se segue]]</h1>
<p class="lead">[[Coiman is at {VERSION}. It is used and tested most on Windows. The Linux packages are built and installed by the release's own checks, but fewer people have tried them by hand. The macOS app is built and started by its own checks, and has come with each release since 0.10. Stability comes first: a release ships when its checks pass, and the dates are guesses.||O Coiman está na versão {VERSION}. É mais usado e testado no Windows. Os pacotes para Linux são criados e instalados pelos testes de cada versão, mas menos pessoas os experimentaram. A aplicação para macOS é criada e iniciada pelos seus próprios testes, e vem em cada versão desde a 0.10. A estabilidade vem primeiro: uma versão sai quando os testes passam, e as datas são estimativas.]]</p>
<div class="wide"><table class="plan"><thead><tr><th scope=col>[[Version||Versão]]</th><th scope=col>[[What||O quê]]</th><th scope=col>[[Expected||Previsão]]</th></tr></thead><tbody>
{step("0.10", "[[Safety of files and projects. The interface in Portuguese, Spanish and Simplified Chinese||Segurança dos ficheiros e projetos. A interface em português, espanhol e chinês simplificado]]", "[[Released December 2026||Lançada em dezembro de 2026]]")}
{step("0.11", "[[Stability: open bugs fixed, a test for each fix, install and update checked, the main journeys checked on Windows and Linux||Estabilidade: erros em aberto corrigidos, um teste por correção, instalação e atualização verificadas, os percursos principais verificados no Windows e no Linux]]", "[[January 2027, when its checks pass||janeiro de 2027, quando os testes passarem]]")}
{step("[[Then||Depois]]", "[[Language services (then HolyC and CURSED), the right-to-left interface (Hebrew, Arabic, Hindi, Urdu), environment and changes, the editor, access, converting code||Serviços de linguagem (depois HolyC e CURSED), a interface da direita para a esquerda (hebraico, árabe, hindi, urdu), ambiente e alterações, o editor, acessibilidade, converter código]]", "[[In that order, dated when each is clear||Por esta ordem, com data quando cada um estiver claro]]")}
{step("1.0", "[[No known critical bug or loss of data, each platform tested, documentation complete||Sem erros críticos nem perdas de dados conhecidos, cada plataforma testada, documentação completa]]", "[[When that holds||Quando isso se cumprir]]")}
</tbody></table></div>
<p class="further"><a href="~docs/roadmap.html">[[The whole roadmap: ROADMAP.md||O plano completo: ROADMAP.md]]</a>. [[Have a Mac, a board, a screen reader or another thing we don't?||Tem um Mac, uma placa, um leitor de ecrã ou outra coisa que não temos?]] <a href="~docs/help-wanted.html">[[You can help without writing code||Pode ajudar sem escrever código]]</a>.</p>"""

legal = f"""<h1>[[Legal and privacy||Legal e privacidade]]</h1>
<p class="lead">[[In plain words. Last changed on 29 November 2026.||Em palavras simples. Última alteração em 29 de novembro de 2026.]]</p>
{h2("who", "[[Who makes Coiman||Quem faz o Coiman]]")}
<p>Manuel Pereira. [[Write to||Contacto:]] <a href="mailto:{MAIL}">{MAIL}</a>[[, or open an||, ou abra um]] <a href="{GH}/issues">[[issue on GitHub||pedido no GitHub]]</a>. [[Report security problems privately through||Comunique problemas de segurança em privado através de]] <a href="{GH}/security">[[GitHub's security page||página de segurança do GitHub]]</a>.</p>
{h2("licence", "[[The licence||A licença]]")}
<p>[[Coiman IDE is free and open source, under the||O Coiman IDE é gratuito e de código aberto, com a]] <a href="{DOC}LICENSE">[[MIT licence||licença MIT]]</a>[[: you may use it, copy it, change it and pass it on, keeping its notice. It comes without any warranty, as the licence says. There is no account, nothing to pay and no further terms to accept. The libraries and data inside it have licences of their own.||: pode usá-lo, copiá-lo, alterá-lo e distribuí-lo, mantendo o aviso. É fornecido sem qualquer garantia, como diz a licença. Não há conta, nada a pagar, nem mais condições a aceitar. As bibliotecas e os dados incluídos têm as suas próprias licenças.]]</p>
{h2("program", "[[Privacy of the program||Privacidade do programa]]")}
<p>[[It sends nothing about you to anyone.||Não envia nada sobre si a ninguém.]] <a href="~privacy.html">PRIVACY.md</a> [[says every file it reads and writes, and every time it can connect.||indica todos os ficheiros que lê e escreve e todas as vezes em que se pode ligar.]]</p>
{h2("site", "[[Privacy of this site||Privacidade deste sítio]]")}
<p>[[No cookies, no counters, no advertising, and nothing loaded from elsewhere. The layout and theme you choose and the tabs you open are kept in your own browser and sent to no one. The site is hosted by GitHub Pages: GitHub receives your IP address when you open it, as any host does, and may keep it for security||Sem cookies, contadores ou publicidade, e nada é carregado de outros sítios. A disposição e o tema que escolhe e os separadores que abre ficam no seu navegador e não são enviados a ninguém. O sítio está alojado no GitHub Pages: o GitHub recebe o seu endereço IP quando o abre, como qualquer alojamento, e pode guardá-lo por segurança]] (<a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">[[GitHub's privacy statement||declaração de privacidade do GitHub, em inglês]]</a>). [[If you write to the address above, your message is used only to answer you.||Se escrever para o endereço acima, a mensagem serve apenas para lhe responder.]]</p>
{h2("names", "[[Names and trademarks||Nomes e marcas]]")}
<p>[[Windows, macOS, Visual Studio Code, GitHub, Linux, Git, Vim, PostgreSQL, MySQL, MongoDB, Redis, Rust, Python and the other names here belong to their owners. Coiman isn't connected with them or endorsed by them.||Windows, macOS, Visual Studio Code, GitHub, Linux, Git, Vim, PostgreSQL, MySQL, MongoDB, Redis, Rust, Python e os outros nomes aqui referidos pertencem aos seus donos. O Coiman não está ligado a eles nem é apoiado por eles.]]</p>"""

# Every page: its file, its name in the tree, its kind of icon, its folder, how it is shown, its title.
PAGES = [
    ("index.html", "[[welcome.md||bemvindo.md]]", "md", "", "welcome", "[[Welcome||Bem-vindo]]", welcome),
    ("connections.html", "[[connections.toml||ligacoes.toml]]", "toml", "", "code", "[[Everything it connects to||Tudo a que se liga]]", connections),
    ("file-undo.html", "file_undo.rs", "rs", "src", "code", "[[Written to be read||Escrito para ser lido]]", file_undo),
    ("features.html", "[[features.rs||funcoes.rs]]", "rs", "src", "page", "[[What's inside||O que traz]]", features),
    ("safety.html", "[[safety.rs||seguranca.rs]]", "rs", "src", "page", "[[Careful with your work||Cuidado com o seu trabalho]]", safety),
    ("install.html", "[[install.sh||instalar.sh]]", "sh", "", "page", "[[Download||Transferir]]", install),
    ("plan.html", "[[plan.md||plano.md]]", "md", "", "page", "[[What comes next||O que se segue]]", plan),
    ("legal.html", "legal.md", "md", "", "page", "[[Legal and privacy||Legal e privacidade]]", legal),
]
for source, page in DOCS:
    folder, name = posixpath.split(source)
    PAGES.append((page, name, "md", folder, "doc", name, source))

# A small project to edit in the browser (editor.js): each file a page, and all of them in
# sample.json for completion and going to definitions across files. Edits stay in the browser.
SAMPLE = (
    ("Cargo.toml", "toml"),
    ("README.md", "md"),
    ("src/main.rs", "rs"),
    ("src/task.rs", "rs"),
)


def sample_body(file, kind):
    text = (HERE / "sample" / file).read_text(encoding="utf-8").replace("\r\n", "\n")
    # Escaped so that nothing in the code is read as a [[English||Português]] pair or a marker.
    safe = esc(text).replace("[", "&#91;").replace("|", "&#124;").replace("]", "&#93;")
    return f'<div class="sample" data-file="{file}" data-lang="{kind}" data-src="@sample.json"><pre class="src">{safe}</pre></div>'


for file, kind in SAMPLE:
    folder, name = posixpath.split("sample/" + file)
    page = "sample/" + file.replace("/", "-").replace(".", "-") + ".html"
    PAGES.append((page, name, kind, folder, "edit", name, sample_body(file, kind)))

ORDER = ["index.html", "connections.html", "src", "sample", "docs", "changelog.html", "install.html", "legal.html", "plan.html", "privacy.html"]


def tree(here):
    def item(p):
        path, name, kind = p[0], p[1], p[2]
        cur = ' aria-current="page"' if path == here else ""
        return f'<li><a href="~{path}" class="f-{kind}"{cur}>{FILE}{name}</a></li>'
    def folder(path):
        subs = sorted({p[3] for p in PAGES if p[3].startswith(path + "/")})
        inner = "".join(folder(sub) for sub in subs if sub.count("/") == path.count("/") + 1)
        files = "".join(item(p) for p in PAGES if p[3] == path)
        return f'<li><details open><summary>{CHEV}{FOLDER}{posixpath.basename(path)}</summary><ul>{inner}{files}</ul></details></li>'

    out = []
    for entry in ORDER:
        if any(p[3] == entry or p[3].startswith(entry + "/") for p in PAGES):
            out.append(folder(entry))
        else:
            out.append(item(next(p for p in PAGES if p[0] == entry)))
    return f'<details open class="root"><summary>{CHEV}{FOLDER}coiman-ide <small>v{VERSION}</small></summary><ul>{"".join(out)}</ul></details>'


# The themes, most of them built into the app with the same colours (style.css has each one's).
THEMES = (
    ("dark", "Coiman Dark", "#0e1a33", "#4c9bff"),
    ("light", "Coiman Light", "#ffffff", "#1560c9"),
    ("modern", "Dark Modern", "#1f1f1f", "#4daafc"),
    ("forest", "[[Forest||Floresta]]", "#11201b", "#6fd1a0"),
    ("dusk", "[[Dusk||Crepúsculo]]", "#211a2d", "#ff9e80"),
    ("olive", "Olive Console", "#343a20", "#e0b23a"),
    ("green", "Green Terminal", "#0a110b", "#41e06a"),
    ("amber", "Amber Terminal", "#120c04", "#f0a830"),
    ("mocha", "Catppuccin Mocha", "#1e1e2e", "#cba6f7"),
    ("latte", "Catppuccin Latte", "#eff1f5", "#8839ef"),
    ("dracula", "Dracula", "#282a36", "#bd93f9"),
    ("nord", "Nord", "#2e3440", "#88c0d0"),
    ("tokyo", "Tokyo Night", "#1a1b26", "#7aa2f7"),
    ("gruvbox", "Gruvbox Dark", "#282828", "#fabd2f"),
    ("onedark", "One Dark Pro", "#282c34", "#61afef"),
    ("contrast", "[[High contrast||Alto contraste]]", "#000000", "#66c2ff"),
)
THEME_BOXES = "".join(
    f'<label><input type="radio" name="theme" id="t-{i}" value="{i}"{" checked" if i == "dark" else ""}>{n}'
    f'<b aria-hidden="true" style="background:linear-gradient(90deg,{a} 55%,{b} 55%)"></b></label>'
    for i, n, a, b in THEMES
)

# The window's layouts, as in the app's Settings > Look > Layout.
LAYOUTS = (
    ("dock", "Dock", "[[Tools in a dock at the bottom, opening over the page||Ferramentas numa dock em baixo, que abrem sobre a página]]"),
    ("islands", "[[Islands||Ilhas]]", "[[Rounded panels with gaps, and a bar of tools on the left||Painéis arredondados com espaços, e uma barra de ferramentas à esquerda]]"),
    ("classic", "[[Classic||Clássica]]", "[[Square panels, edge to edge||Painéis quadrados, lado a lado]]"),
)
LAYOUT_BOXES = "".join(
    f'<label><input type="radio" name="layout" id="l-{i}" value="{i}"{" checked" if i == "dock" else ""}>'
    f'<span>{n}<small>{d}</small></span><b class="lay lay-{i}" aria-hidden="true"><i></i><i></i></b></label>'
    for i, n, d in LAYOUTS
)

DOCK = (
    f'<button type="button" class="dk" data-do="side" popovertarget="files" aria-label="[[Explorer||Explorador]]" title="[[Explorer||Explorador]]">{FILES}</button>'
    f'<button type="button" class="dk" data-do="find" aria-label="[[Search||Procurar]]" title="[[Search||Procurar]] (Ctrl+K)" hidden>{GLASS}</button>'
    f'<a class="dk" href="~changelog.html" aria-label="[[Changes in each version||Alterações em cada versão]]" title="[[Changes||Alterações]]">{BRANCH}</a>'
    f'<a class="dk" href="~features.html" aria-label="[[What is inside||O que traz]]" title="[[Features||Funcionalidades]]">{BLOCKS}</a>'
    f'<button type="button" class="dk" popovertarget="exts" aria-label="[[Extensions: search those made for Zed||Extensões: procurar as feitas para o Zed]]" title="[[Extensions||Extensões]]">{PUZZLE}</button><i class="sep"></i>'
    f'<button type="button" class="dk" popovertarget="term" aria-label="[[Terminal: install commands||Terminal: comandos de instalação]]" title="[[Terminal||Terminal]]">{TERM}</button>'
    f'<button type="button" class="dk" popovertarget="problems" aria-label="[[Problems||Problemas]]" title="[[Problems||Problemas]]">{WARN}</button>'
    f'<button type="button" class="dk" popovertarget="outline" aria-label="[[Outline||Estrutura]]" title="[[Outline||Estrutura]]">{LINES}</button>'
)

SHEETS = f"""<div popover id="term" class="sheet term" aria-label="[[Terminal||Terminal]]"><div class="sh-head">{TERM}<b>[[Terminal||Terminal]]</b><span>[[Install commands to copy. This page runs nothing.||Comandos de instalação para copiar. Esta página não executa nada.]]</span><button type="button" popovertarget="term" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div>
<p class="tl"><b>PowerShell</b> · Windows · Scoop</p><pre tabindex="0"><code>{shell_lines("PS&gt; ", SCOOP)}</code></pre>
<p class="tl"><b>bash</b> · Debian, Ubuntu, Mint</p><pre tabindex="0"><code>{shell_lines("$ ", APT)}</code></pre>
<p class="tl"><a href="~install.html">[[Every way to install||Todas as formas de instalar]]</a> · <a href="~docs/install-linux.html">INSTALL-LINUX.md</a></p></div>
<div popover id="problems" class="sheet" aria-label="[[Problems||Problemas]]"><div class="sh-head">{WARN}<b>[[Problems||Problemas]]</b><span>[[None known on this page. Found one in Coiman?||Nenhum conhecido nesta página. Encontrou algum no Coiman?]]</span><button type="button" popovertarget="problems" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div>
<ul class="menu"><li><a href="{GH}/issues">{WARN}<span>[[Problems and ideas, on GitHub||Problemas e ideias, no GitHub]]</span><small>issues</small></a></li>
<li><a href="{GH}/security">{SHIELD}<span>[[A security problem, told privately||Um problema de segurança, comunicado em privado]]</span><small>security</small></a></li>
<li><a href="~docs/help-wanted.html">{FILE}<span>[[Help without writing code||Ajudar sem escrever código]]</span><small>HELP-WANTED.md</small></a></li></ul></div>
<div popover id="exts" class="sheet exts" aria-label="[[Extensions||Extensões]]"><div class="sh-head">{PUZZLE}<b>[[Extensions||Extensões]]</b><span class="x-when">[[Zed's extensions||Extensões do Zed]]</span><button type="button" popovertarget="exts" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div>
<p class="x-note">[[Installing Zed's extensions in Coiman is coming in a later version. For now, search them here and read their code.||Instalar extensões do Zed no Coiman chega numa versão futura. Por agora, procure-as aqui e leia o código delas.]]</p>
<div class="pf">{GLASS}<input type="search" class="x-find" aria-label="[[Search Zed's extensions||Procurar extensões do Zed]]" placeholder="[[Search Zed's extensions||Procurar extensões do Zed]]" autocomplete="off" spellcheck="false" disabled></div>
<ul class="xlist" data-src="@zed-extensions.json" data-none="[[Nothing by that name||Nada com esse nome]]" data-missing="[[The list of Zed's extensions isn't here. It is taken from Zed when the site is put online, and wasn't this time.||A lista de extensões do Zed não está aqui. É obtida do Zed quando o site é publicado, e desta vez não foi.]]" data-from="[[List from Zed on||Lista do Zed de]]" data-more="[[more: type to narrow||mais: escreva para filtrar]]"></ul>
<noscript><p class="x-note">[[Searching needs JavaScript.||Procurar precisa de JavaScript.]]</p></noscript></div>
<div popover id="outline" class="sheet" aria-label="[[Outline||Estrutura]]"><div class="sh-head">{LINES}<b>[[Outline||Estrutura]]</b><span class="sh-file"></span><button type="button" popovertarget="outline" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div><nav class="toc">\x01O</nav></div>
<div popover id="files" class="sheet files" aria-label="[[Explorer||Explorador]]"><div class="sh-head">{FILES}<b>[[Project||Projeto]]</b><span></span><button type="button" popovertarget="files" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div><nav class="tree">\x01T</nav></div>
<div popover id="settings" class="sheet settings" aria-label="[[Settings||Definições]]"><div class="sh-head">{GEAR}<b>[[Settings||Definições]]</b><span>[[Kept in this browser only||Guardadas só neste navegador]]</span><button type="button" popovertarget="settings" popovertargetaction="hide" aria-label="[[Close||Fechar]]">{CLOSE}</button></div>
<fieldset class="layouts"><legend>[[Layout||Disposição]]</legend>{LAYOUT_BOXES}</fieldset>
<fieldset class="themes"><legend>[[Theme||Tema]]</legend>{THEME_BOXES}</fieldset>
<fieldset class="langs"><legend>[[Language||Língua]]</legend><a href="@\x01E" lang="en" hreflang="en"[[ aria-current="true"||]]>English</a><a href="@pt/\x01E" lang="pt" hreflang="pt"[[|| aria-current="true"]]>Português</a></fieldset></div>
<div popover id="proj" class="menu-pop" aria-label="coiman-ide"><ul class="menu">
<li><a href="{GH}">{BRANCH}<span>[[Source on GitHub||Código no GitHub]]</span><small>main</small></a></li>
<li><a href="{GH}/releases">{DOWN}<span>[[Every release||Todas as versões]]</span><small>v{VERSION}</small></a></li>
<li><a href="{GH}/issues">{WARN}<span>[[Problems and ideas||Problemas e ideias]]</span><small>issues</small></a></li>
<li><a href="@coiman-ide.asc">{SHIELD}<span>[[Signing key||Chave de assinatura]]</span><small>.asc</small></a></li>
<li><a href="@coiman-ide.sources">{FILE}<span>[[APT repository||Repositório APT]]</span><small>.sources</small></a></li>
<li><a href="@coiman-ide.repo">{FILE}<span>[[RPM repository||Repositório RPM]]</span><small>.repo</small></a></li></ul></div>
<div popover id="get" class="menu-pop get-pop" aria-label="[[Download||Transferir]]"><ul class="menu">
<li><a href="{GH}/releases/latest">{DOWN}<span>[[Windows: setup program or zip||Windows: instalador ou zip]]</span><small>x64</small></a></li>
<li><a href="~install.html#windows">{TERM}<span>[[Windows, with Scoop||Windows, com o Scoop]]</span><small>scoop</small></a></li>
<li><a href="~install.html#linux">{TERM}<span>[[Linux: deb, rpm, AppImage, Flatpak, Snap||Linux: deb, rpm, AppImage, Flatpak, Snap]]</span><small>x64 · ARM64</small></a></li>
<li><a href="~install.html#macos">{FILE}<span>[[macOS: in the next release||macOS: na próxima versão]]</span><small>11+</small></a></li></ul></div>
<dialog class="palette" aria-label="[[Search||Procurar]]"><div class="pf">{GLASS}<input type="text" aria-label="[[Search||Procurar]]" placeholder="[[Search pages, documents, features and themes||Procurar páginas, documentos, funcionalidades e temas]]" autocomplete="off" spellcheck="false"></div>
<ul></ul><p hidden>[[Nothing by that name||Nada com esse nome]]</p></dialog>"""

SHELL = f"""<!doctype html>
<html lang="[[en||pt-PT]]"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>\x01N - Coiman IDE</title>
<meta name="description" content="[[An IDE written in Rust that opens no connection unless you ask for one.||Um IDE escrito em Rust que não abre nenhuma ligação sem que o peça.]]">
<link rel="icon" href="@coiman.svg" type="image/svg+xml"><link rel="stylesheet" href="@style.css"><link rel="home" href="~">
<link rel="alternate" hreflang="en" href="@\x01E"><link rel="alternate" hreflang="pt" href="@pt/\x01E">
<script>try{{const d=document.documentElement.dataset;d.theme=localStorage.getItem('theme')??'';d.layout=localStorage.getItem('layout')??''}}catch(e){{}}</script>
</head><body><!-- Written by site/make.py. Nothing is loaded from elsewhere. site.js opens pages as tabs, searches, and remembers the theme and tabs in this browser. -->
<a class="skip" href="#page">[[Skip to the page||Saltar para a página]]</a>
<header class="titlebar"><a class="brand" href="~" aria-label="Coiman IDE">{LOGO}</a>
<button type="button" class="proj" popovertarget="proj">coiman-ide{CHEV}</button>
<span class="branch">{BRANCH}main</span>
<button type="button" class="find" hidden>{GLASS}<span>[[Search pages, documents, features||Procurar páginas, documentos, funcionalidades]]</span><kbd>Ctrl+K</kbd></button>
<a class="find nojs" href="~docs/features.html">{GLASS}<span>[[Every feature, one by one||Todas as funcionalidades]]</span></a>
<div class="runbox"><a class="run" href="{GH}/releases/latest">{PLAY}<span>[[Download||Transferir]]</span></a><button type="button" class="more" popovertarget="get" aria-label="[[Every download||Todas as transferências]]">{CHEV}</button></div>
<button type="button" class="gear" popovertarget="settings" aria-label="[[Settings: layout, theme and language||Definições: disposição, tema e língua]]" title="[[Settings||Definições]]">{GEAR}</button></header>
<div class="work"><aside class="side" aria-label="[[Project||Projeto]]"><div class="ph"><b>[[Project||Projeto]]</b></div><nav class="tree">\x01T</nav>
<div class="outline"><p class="ph"><b>[[Outline||Estrutura]]</b></p><nav class="toc">\x01O</nav></div></aside>
<main class="ed" data-path="\x01E" data-name="\x01F" data-icon="\x01I" data-kind="\x01K">
<div class="tabs" role="list"><a class="tab on f-\x01I" role="listitem" href="~\x01E" aria-current="page">{FILE}<span>\x01F</span></a><span class="mode">\x01M</span></div>
<div class="crumb">\x01C</div>
<div class="scroll" id="page" tabindex="-1"><article class="\x01K">\x01B</article></div></main></div>
<footer class="status"><span class="left"><span class="ok">{SHIELD}[[0 connections||0 ligações]]</span><span class="hide-s">[[nothing loaded from elsewhere||nada carregado de outros sítios]]</span></span>
<nav class="dock" aria-label="[[Dock||Dock]]">{DOCK}</nav>
<span class="right"><span class="hide-s">v{VERSION}</span><span class="hide-s">UTF-8</span><a class="hide-s" href="~legal.html">[[Legal||Legal]]</a><a href="@\x01E" lang="en" hreflang="en"[[ aria-current="true"||]]>EN</a><a href="@pt/\x01E" lang="pt" hreflang="pt"[[|| aria-current="true"]]>PT</a></span></footer>
{SHEETS}
<script src="@editor.js"></script><script src="@site.js"></script>
</body></html>
"""

MODES = {"welcome": "[[Welcome||Bem-vindo]]", "page": "[[Preview||Pré-visualização]]", "doc": "[[Preview||Pré-visualização · inglês]]", "code": "UTF-8 · LF",
         "edit": "[[Sample project||Projeto de exemplo]]"}


def translate(n, text):
    out = re.sub(r"\[\[(.*?)\|\|(.*?)\]\]", lambda m: m.group(n + 1), text, flags=re.S)
    assert "[[" not in out and "||" not in out, "an unfinished text"
    return out


def bases(text, assets, pages):
    text = re.sub(r'(src|href)="@', rf'\1="{assets}', text)
    text = re.sub(r'(src|href)="~', rf'\1="{pages}', text)
    return text.replace('href=""', 'href="./"').replace('href="index.html"', 'href="./"').replace('href="../index.html"', 'href="../"')


def outline(body, n):
    found = re.findall(r'<h([23]) id="([^"]+)">(.*?)</h\1>', body, re.S)
    if len(found) > 100:
        found = [f for f in found if f[0] == "2"]
    return "<ul>" + "".join(
        f'<li class="o{lvl}"><a href="#{a}">{re.sub(r"<[^>]+>", "", t)}</a></li>' for lvl, a, t in found
    ) + "</ul>" if found else translate(n, '<p class="none">[[No headings in this file||Sem títulos neste ficheiro]]</p>')


(HERE / "sample.json").write_text(json.dumps({file: (HERE / "sample" / file).read_text(encoding="utf-8").replace("\r\n", "\n") for file, _ in SAMPLE}, ensure_ascii=False), encoding="utf-8", newline="\n")
search = {0: [], 1: []}
for n, lang in ((0, ""), (1, "pt/")):
    for path, name, kind, folder, show, title, body in PAGES:
        depth = path.count("/") + (1 if lang else 0)
        assets, pages = "../" * depth, "../" * path.count("/")
        name_t, title_t = translate(n, name), translate(n, title)
        crumb_parts = ["coiman-ide"] + ([folder] if folder else []) + [name_t]
        crumb = "".join(f"<span>{c}</span>" for c in crumb_parts) + '<span class="at"></span>'
        if show == "doc":
            html_body, doc = markdown(body, path, pt=n == 1)
            if n == 1:
                some = "Este documento está a ser traduzido aos poucos: as secções que faltam estão em inglês." if portuguese(body) else "Este documento está em inglês: é o mesmo que está no repositório, no GitHub."
                html_body = f'<p class="en-only">{some}</p>' + html_body
            found = doc.found
        else:
            html_body = translate(n, body)
            found = [(re.sub(r"<[^>]+>", "", t), a) for _l, a, t in re.findall(r'<h([23]) id="([^"]+)">(.*?)</h\1>', html_body, re.S)]
        page = translate(n, SHELL.replace("\x01O", outline(html_body, n) if show != "doc" else "\x01P").replace("\x01T", tree(path)))
        if show == "doc":
            page = page.replace("\x01P", outline(html_body, n))
        fill = {"\x01N": title_t, "\x01E": path, "\x01F": name_t, "\x01I": kind, "\x01K": show,
                "\x01M": translate(n, MODES[show]), "\x01C": crumb}
        for k, v in fill.items():
            page = page.replace(k, v)
        page = bases(page, assets, pages)
        page = page.replace("\x01B", bases(html_body, assets, pages) if show != "doc" else html_body)
        assert "\x01" not in page, path
        out = HERE / lang / path
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(page, encoding="utf-8", newline="\n")
        search[n].append([title_t, name_t, path])
        for text, anchor in found:
            search[n].append([text, name_t, f"{path}#{anchor}"])
    for i, tname, *_ in THEMES:
        search[n].append([translate(n, tname), translate(n, "[[theme||tema]]"), "#theme-" + i])
    for i, lname, _ in LAYOUTS:
        search[n].append([translate(n, lname), translate(n, "[[layout||disposição]]"), "#layout-" + i])
    (HERE / lang / "search.json").write_text(json.dumps(search[n], ensure_ascii=False, separators=(",", ":")), encoding="utf-8", newline="\n")
