//! Markdown preview beside the editor, following the text as it is typed.

use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use coiman_core::language::markdown::{self, Align as Cell, Block, Callout, Inline, Item, Note, Style};
use coiman_core::language::web_pictures;
use eframe::egui::{self, Align, Color32, FontId, Sense, Stroke, text::LayoutJob};

use crate::app::views::md_math::{Drawn, Formulas};
use crate::app::{CodeApp, repaint};
use crate::ui::theme;

/// Pictures larger than this aren't read.
const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;
/// Code blocks remembered with their colors.
const MAX_CODE_CACHE: usize = 400;

enum Picture {
    /// The picture, and the size it's meant to be shown at.
    Loading(Receiver<Result<(egui::ColorImage, egui::Vec2), String>>),
    Ready(egui::TextureHandle, egui::Vec2),
    Failed(String),
    /// A file outside the open folder: read only when asked to.
    Outside,
}

/// A picture on the web.
enum Web {
    /// Not on this computer: fetched only when asked to.
    Away,
    Fetching(Receiver<Result<PathBuf, String>>),
    Kept(PathBuf),
    Failed(String),
}

/// How a text is drawn and what it holds, kept from frame to frame.
#[derive(Default)]
pub(crate) struct MdPreview {
    pub(crate) open: bool,
    /// A document shown as Markdown though its name doesn't say so (an export, say).
    pub(crate) forced: Option<u64>,
    /// Blocks of this version of this document.
    parsed: Option<(u64, u64, Vec<Block>)>,
    pictures: HashMap<PathBuf, Picture>,
    /// Pictures on the web, by address.
    web: HashMap<String, Web>,
    formulas: Formulas,
    /// Where the cursor was (doc uid, line), to bring a heading it goes to into view.
    followed: Option<(u64, usize)>,
    /// Mermaid diagrams, by a hash of their text, look and scale.
    diagrams: HashMap<u64, Picture>,
    /// The diagram each block showed last, kept on screen while an edited one is drawn.
    shown_diagrams: HashMap<usize, u64>,
    /// Colors of code blocks, by a hash of their language and text.
    code: HashMap<u64, Option<Vec<Vec<coiman_core::language::highlight::Span>>>>,
    /// A heading to bring into view, by its anchor.
    scroll_to: Option<String>,
    /// Heights of the top-level blocks as last drawn, and what for: (doc uid,
    /// version, width). Blocks out of view take their height without being laid out.
    heights: Vec<f32>,
    heights_for: (u64, u64, i32),
}

fn is_markdown(doc: &crate::document::Document) -> bool {
    matches!(doc.extension().as_str(), "md" | "markdown") || is_mermaid(doc) || is_plantuml(doc)
}

/// A PlantUML file: previewed as its diagram.
fn is_plantuml(doc: &crate::document::Document) -> bool {
    matches!(doc.extension().as_str(), "puml" | "plantuml" | "pu" | "iuml" | "wsd")
}

/// A fenced block's language that is a diagram: Mermaid or PlantUML.
fn diagram_lang(lang: &str) -> Option<bool> {
    let lang = lang.to_ascii_lowercase();
    match lang.as_str() {
        "mermaid" => Some(false),
        "plantuml" | "puml" => Some(true),
        _ => None,
    }
}

/// A Mermaid file: previewed as the one diagram it holds.
fn is_mermaid(doc: &crate::document::Document) -> bool {
    matches!(doc.extension().as_str(), "mmd" | "mermaid")
}

/// Diagrams remembered at once (each is a texture).
const MAX_DIAGRAMS: usize = 32;

/// What a frame of the preview needs to know, and what was clicked in it.
struct Draw<'a> {
    size: f32,
    /// The Markdown file's folder, which relative paths start from.
    dir: Option<&'a Path>,
    /// The open folder, which paths starting with `/` start from, as on GitHub.
    root: Option<&'a Path>,
    /// The longest side a texture can have here.
    max_side: usize,
    pictures: &'a mut HashMap<PathBuf, Picture>,
    web: &'a mut HashMap<String, Web>,
    formulas: &'a mut Formulas,
    diagrams: &'a mut HashMap<u64, Picture>,
    shown_diagrams: &'a mut HashMap<usize, u64>,
    /// Pixels per point, for drawing diagrams sharp.
    ppp: f32,
    code: &'a mut HashMap<u64, Option<Vec<Vec<coiman_core::language::highlight::Span>>>>,
    scroll_to: &'a mut Option<String>,
    /// Whether a click on a task's box changes the text.
    editable: bool,
    clicked: Option<String>,
    /// The task whose box was clicked: where its mark is in the text.
    task: Option<usize>,
    /// Where the link under the pointer leads.
    hovered: Option<String>,
    /// The block being drawn is the last in its quote, list item or note.
    closing: bool,
}

impl<'a> Draw<'a> {
    fn new(
        ui: &egui::Ui,
        preview: &'a mut MdPreview,
        size: f32,
        dir: Option<&'a Path>,
        root: Option<&'a Path>,
        editable: bool,
    ) -> Self {
        preview.formulas.poll(ui.ctx());
        Draw {
            size,
            dir,
            root,
            max_side: ui.ctx().input(|i| i.max_texture_side).max(1024),
            pictures: &mut preview.pictures,
            web: &mut preview.web,
            formulas: &mut preview.formulas,
            diagrams: &mut preview.diagrams,
            shown_diagrams: &mut preview.shown_diagrams,
            ppp: ui.ctx().pixels_per_point(),
            code: &mut preview.code,
            scroll_to: &mut preview.scroll_to,
            editable,
            clicked: None,
            task: None,
            hovered: None,
            closing: false,
        }
    }
}

/// A formula inside text: its place in chars, and its picture.
struct Formula {
    at: usize,
    drawn: Drawn,
}

/// Text ready to be laid out.
struct Laid {
    job: LayoutJob,
    /// Char ranges and where they lead.
    links: Vec<(usize, usize, String)>,
    formulas: Vec<Formula>,
    /// How far the line text is written on is below the middle of its row.
    baseline: f32,
}

/// A letter that holds the place of a formula, as wide as it needs by its size.
const HOLDER: &str = "\u{a0}";

/// How wide [`HOLDER`] is, for its font size.
fn holder_width(ui: &egui::Ui) -> f32 {
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(HOLDER.to_owned(), FontId::proportional(100.0), Color32::WHITE));
    galley.rows.first().and_then(|r| r.glyphs.first()).map_or(0.25, |g| g.advance_width / 100.0).max(0.01)
}

/// How far the line text is written on is below the middle of a row of it.
fn baseline(ui: &egui::Ui, size: f32) -> f32 {
    let galley = ui.fonts_mut(|f| f.layout_no_wrap("x".to_owned(), FontId::proportional(size), Color32::WHITE));
    galley.rows.first().and_then(|r| Some(r.glyphs.first()?.pos.y - r.size.y / 2.0)).unwrap_or(size * 0.3)
}

/// Whether text reads from the right: its first letter with a direction does.
fn reads_from_right(inlines: &[Inline]) -> bool {
    inlines
        .iter()
        .find_map(|inline| match inline {
            Inline::Text(text, style) if !style.code => crate::ui::bidi_row::first_direction(text),
            _ => None,
        })
        .unwrap_or(false)
}

/// The same for blocks: what the first text in them does.
fn blocks_read_from_right(blocks: &[Block]) -> bool {
    blocks
        .iter()
        .find_map(|block| match block {
            Block::Paragraph(text) | Block::Heading { text, .. } => Some(reads_from_right(text)),
            _ => None,
        })
        .unwrap_or(false)
}

/// A formula's text, for when it can't be drawn.
fn tex_source(tex: &str, display: bool) -> String {
    if display { format!("$${tex}$$") } else { format!("${tex}$") }
}

fn layout(ui: &egui::Ui, d: &mut Draw, inlines: &[Inline], size: f32, heading: bool) -> Laid {
    let pal = theme::colors();
    let strong = ui.visuals().strong_text_color();
    let mut job = LayoutJob::default();
    let mut links = Vec::new();
    let mut formulas = Vec::new();
    let mut chars = 0;
    let color = if heading { strong } else { pal.text };
    let mut drawn: Vec<Option<Drawn>> = inlines
        .iter()
        .map(|inline| match inline {
            Inline::Math { tex, display } => d.formulas.get(ui.ctx(), tex, *display, size, color),
            _ => None,
        })
        .collect();
    // Rows with formulas in them are centered, so there's room both above and below.
    let has_math = drawn.iter().any(Option::is_some);
    let (holder, below) = if has_math { (holder_width(ui), baseline(ui, size)) } else { (1.0, 0.0) };
    for (n, inline) in inlines.iter().enumerate() {
        if let Some(drawn) = drawn[n].take() {
            let reach = (drawn.above - below).max(drawn.below + below);
            let format = egui::TextFormat {
                font_id: FontId::proportional((drawn.width / holder).max(0.1)),
                line_height: Some((reach * 2.0).ceil()),
                color: Color32::TRANSPARENT,
                valign: Align::Center,
                ..Default::default()
            };
            job.append(HOLDER, 0.0, format);
            formulas.push(Formula { at: chars, drawn });
            chars += 1;
            continue;
        }
        let source;
        let (text, style) = match inline {
            Inline::Text(text, style) => (text.as_str(), style.clone()),
            Inline::Break => ("\n", Style::default()),
            // Pictures are drawn between runs of text; one inside a table cell shows its alt text.
            Inline::Image { alt, link, .. } => (alt.as_str(), Style { link: link.clone(), ..Style::default() }),
            Inline::Math { tex, display } => {
                source = tex_source(tex, *display);
                (source.as_str(), Style { code: true, ..Style::default() })
            }
            Inline::Anchor(_) => continue,
        };
        let mut format = egui::TextFormat {
            font_id: FontId::proportional(size),
            color: if heading || style.bold { strong } else { pal.text },
            italics: style.italic,
            ..Default::default()
        };
        if has_math {
            format.valign = Align::Center;
        }
        if style.code {
            format.font_id = FontId::monospace(size * 0.9);
            format.background = pal.hover_bg;
        }
        if style.sub || style.sup {
            format.font_id.size *= 0.75;
            format.valign = if style.sup { Align::TOP } else { Align::BOTTOM };
        }
        if style.strike {
            format.strikethrough = Stroke::new(1.0, format.color);
        }
        if let Some(url) = &style.link {
            format.color = pal.accent;
            format.underline = Stroke::new(1.0, pal.accent);
            let count = text.chars().count();
            links.push((chars, chars + count, url.clone()));
        }
        chars += text.chars().count();
        job.append(text, 0.0, format);
    }
    Laid { job, links, formulas, baseline: below }
}

/// Where a link leads, in full: for a file outside the open folder, its whole path.
fn shown_address(d: &Draw, url: &str) -> String {
    if is_remote(url) || url.starts_with('#') {
        return url.to_owned();
    }
    match local_path(d.dir, d.root, url) {
        Some(path) if is_outside(d.dir, d.root, &path) => t!("{path} (outside the open folder)", path = path.display()),
        _ => url.to_owned(),
    }
}

/// Paints laid-out text at `pos`. Notes the link that was clicked, and shows where each leads.
fn paint_text(
    ui: &mut egui::Ui,
    d: &mut Draw,
    pos: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    laid: &Laid,
    id: egui::Id,
) {
    let links = &laid.links;
    // Text read from the right is laid out to the left of `pos`.
    let rect = galley.rect.translate(pos.to_vec2());
    let response = ui.interact(rect, id, if links.is_empty() { Sense::hover() } else { Sense::click() });
    let mut under = None;
    if !links.is_empty()
        && let Some(pointer) = response.hover_pos()
    {
        let at = galley.cursor_from_pos(pointer - pos).index.0;
        under = links.iter().find(|(start, end, _)| (*start..*end).contains(&at)).map(|l| l.2.clone());
    }
    let mut formulas = laid.formulas.iter().peekable();
    let mut at = 0;
    for row in &galley.rows {
        for glyph in &row.glyphs {
            if let Some(formula) = formulas.next_if(|f| f.at == at) {
                let Drawn { texture, width, above, below } = &formula.drawn;
                let line = pos.y + row.pos.y + row.size.y / 2.0 + laid.baseline;
                let left = pos.x + row.pos.x + glyph.pos.x;
                let place =
                    egui::Rect::from_min_size(egui::pos2(left, line - above), egui::vec2(*width, above + below));
                formula_image(ui, texture, place);
            }
            at += 1;
        }
        at += usize::from(row.ends_with_newline);
    }
    ui.painter().galley(pos, galley, theme::colors().text);
    if let Some(url) = under {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        let address = shown_address(d, &url);
        if response.on_hover_text(address.as_str()).clicked() {
            d.clicked = Some(url);
        }
        d.hovered = Some(address);
    }
}

/// A formula's picture, on whole pixels so it stays sharp.
fn formula_image(ui: &egui::Ui, texture: &egui::TextureHandle, place: egui::Rect) {
    let ppp = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let min = egui::pos2(snap(place.left()), snap(place.top()));
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), egui::Rect::from_min_size(min, place.size()), uv, Color32::WHITE);
}

/// A formula on a line of its own, in the middle; a wide one scrolls sideways.
fn math_block(ui: &mut egui::Ui, d: &mut Draw, tex: &str, display: bool) {
    let pal = theme::colors();
    let Some(drawn) = d.formulas.get(ui.ctx(), tex, display, d.size * if display { 1.1 } else { 1.0 }, pal.text) else {
        let source = egui::RichText::new(tex_source(tex, display)).font(FontId::monospace(d.size * 0.9));
        ui.add(egui::Label::new(source.color(pal.text)).wrap());
        return;
    };
    let size = egui::vec2(drawn.width, drawn.above + drawn.below);
    let room = ui.available_width();
    if size.x <= room {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(room, size.y), Sense::hover());
        formula_image(ui, &drawn.texture, egui::Rect::from_center_size(rect.center(), size));
        return;
    }
    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        formula_image(ui, &drawn.texture, rect);
    });
}

/// Brings what a link leads to into view, if it's here.
fn scroll_here(d: &mut Draw, all: &[Inline], response: &egui::Response) {
    let Some(wanted) = d.scroll_to.as_deref() else { return };
    if all.iter().any(|i| matches!(i, Inline::Anchor(a) if a == wanted)) {
        response.scroll_to_me(Some(Align::TOP));
        *d.scroll_to = None;
    }
}

/// Text that wraps to the width it's given.
fn paragraph(ui: &mut egui::Ui, d: &mut Draw, inlines: &[Inline], size: f32, heading: bool) -> egui::Response {
    let mut laid = layout(ui, d, inlines, size, heading);
    let width = ui.available_width();
    laid.job.wrap.max_width = width;
    let from_right = reads_from_right(inlines) && width.is_finite();
    if from_right {
        laid.job.halign = Align::RIGHT;
    }
    let galley = ui.fonts_mut(|f| f.layout_job(laid.job.clone()));
    let size = if from_right { egui::vec2(width, galley.size().y) } else { galley.size() };
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let at = if from_right { rect.right_top() } else { rect.min };
    paint_text(ui, d, at, galley, &laid, response.id.with("text"));
    scroll_here(d, inlines, &response);
    response
}

/// Runs of text with the pictures and formulas of their own between them, each on its own line.
fn inlines(ui: &mut egui::Ui, d: &mut Draw, all: &[Inline]) {
    let mut run = Vec::new();
    for inline in all {
        match inline {
            Inline::Image { alt, url, link } => {
                if !run.is_empty() {
                    paragraph(ui, d, &std::mem::take(&mut run), d.size, false);
                }
                picture(ui, d, alt, url, link.as_deref());
            }
            Inline::Math { tex, display } if *display || too_wide(ui, d, tex) => {
                if !run.is_empty() {
                    paragraph(ui, d, &std::mem::take(&mut run), d.size, false);
                }
                math_block(ui, d, tex, *display);
            }
            other => run.push(other.clone()),
        }
    }
    if !run.is_empty() {
        paragraph(ui, d, &run, d.size, false);
    }
}

/// Whether a formula inside a line is wider than the page.
fn too_wide(ui: &egui::Ui, d: &mut Draw, tex: &str) -> bool {
    let drawn = d.formulas.get(ui.ctx(), tex, false, d.size, theme::colors().text);
    drawn.is_some_and(|f| f.width > ui.available_width())
}

fn is_remote(url: &str) -> bool {
    ["http://", "https://", "mailto:", "ftp://"].iter().any(|p| url.to_ascii_lowercase().starts_with(p))
}

/// Text with `%20` and the like decoded.
fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let raw = text.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if raw[i] == b'%'
            && let (Some(Some(a)), Some(Some(b))) = (raw.get(i + 1).map(|&b| hex(b)), raw.get(i + 2).map(|&b| hex(b)))
        {
            bytes.push((a * 16 + b) as u8);
            i += 3;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether a file is neither in the open folder nor in the Markdown file's, once `..` and
/// links on the disk are followed. Nothing is read but whether a name is such a link: one
/// could lead to another computer.
fn is_outside(dir: Option<&Path>, root: Option<&Path>, path: &Path) -> bool {
    use std::path::Component;
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(plain.components().next_back(), Some(Component::Normal(_))) {
                    return true;
                }
                plain.pop();
            }
            other => plain.push(other),
        }
    }
    let inside = |base: &Path| {
        let base: PathBuf = base.components().collect();
        let Ok(rest) = plain.strip_prefix(&base) else { return false };
        let mut at = base;
        rest.components().all(|part| {
            at.push(part);
            !std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink())
        })
    };
    ![root, dir].into_iter().flatten().any(inside)
}

/// A path written in a link, with `%20` and the like decoded and any `#part` dropped.
/// `/x` starts from the open folder, as GitHub reads it. Network paths (`//host/share`)
/// are refused: reading one would connect to that host, and Windows would send it the
/// user's credentials.
fn local_path(dir: Option<&Path>, root: Option<&Path>, url: &str) -> Option<PathBuf> {
    let url = url.split(['#', '?']).next().unwrap_or("");
    if url.is_empty() || url.starts_with("data:") {
        return None;
    }
    let text = decoded(url.trim_start_matches("file://"));
    if text.starts_with("//") || text.starts_with("\\\\") {
        return None;
    }
    let path = PathBuf::from(&text);
    let path = if let Some(inside) = text.strip_prefix(['/', '\\']) {
        root.or(dir)?.join(inside)
    } else if PathBuf::from(&text).is_absolute() {
        PathBuf::from(&text)
    } else {
        dir?.join(path)
    };
    let network = matches!(
        path.components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(
            p.kind(),
            std::path::Prefix::UNC(..) | std::path::Prefix::VerbatimUNC(..) | std::path::Prefix::DeviceNS(..)
        )
    );
    // One kind of separator, the system's.
    (!network).then(|| path.components().collect())
}

fn load_picture(ctx: &egui::Context, path: PathBuf, max_side: usize) -> Picture {
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_PICTURE_BYTES) {
        return Picture::Failed(t!("too large to show").to_owned());
    }
    let (tx, rx) = mpsc::channel();
    let wake = repaint(ctx);
    std::thread::spawn(move || {
        let svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let image = if svg {
            std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| crate::app::svg_preview::draw(&text))
                // Drawn larger than it's meant to be, for sharpness.
                .map(|(size, pixels, [w, h])| {
                    (egui::ColorImage::from_rgba_premultiplied(size, &pixels), egui::vec2(w, h))
                })
        } else {
            crate::app::image_view::decode(&path, max_side).map(|d| {
                // Shown at most at the size it was fitted to.
                let natural = egui::vec2(d.size[0] as f32, d.size[1] as f32);
                (egui::ColorImage::from_rgba_unmultiplied(d.size, &d.rgba), natural)
            })
        };
        let _ = tx.send(image);
        wake();
    });
    Picture::Loading(rx)
}

/// A line of dim text in a picture's place, which may be clicked.
fn note(ui: &mut egui::Ui, d: &mut Draw, text: String, target: Option<String>) {
    let label = egui::RichText::new(text).font(FontId::proportional(d.size * 0.9)).color(theme::colors().text_dim);
    let response = ui.add(egui::Label::new(label).sense(Sense::click()));
    if let Some(target) = target {
        let address = shown_address(d, &target);
        let response = response.on_hover_text(address.as_str());
        if response.hovered() {
            d.hovered = Some(address);
        }
        if response.clicked() {
            d.clicked = Some(target);
        }
    }
}

/// What stands in for a picture that isn't read by itself: where it is, what reading it
/// means, and a button. Says whether it was clicked.
fn placeholder(
    ui: &mut egui::Ui,
    d: &mut Draw,
    name: &str,
    place: &str,
    why: &[String],
    button: &str,
    link: Option<&str>,
) -> bool {
    let pal = theme::colors();
    let mut asked = false;
    egui::Frame::new().stroke(Stroke::new(1.0, pal.border)).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| {
        ui.vertical(|ui| {
            note(ui, d, format!("🖼 {name}"), link.map(str::to_owned));
            let address = egui::RichText::new(place).font(FontId::monospace(d.size * 0.8)).color(pal.text);
            ui.add(egui::Label::new(address).wrap());
            for line in why {
                let line = egui::RichText::new(line).font(FontId::proportional(d.size * 0.85)).color(pal.text_dim);
                ui.add(egui::Label::new(line).wrap());
            }
            asked = ui.button(button).clicked();
        });
    });
    asked
}

fn picture(ui: &mut egui::Ui, d: &mut Draw, alt: &str, url: &str, link: Option<&str>) {
    let name = if alt.is_empty() { "picture" } else { alt };
    if is_remote(url) {
        return web_picture(ui, d, alt, url, link);
    }
    let Some(path) = local_path(d.dir, d.root, url) else {
        return note(ui, d, format!("[{name}]"), None);
    };
    if !d.pictures.contains_key(&path) {
        let picture = if is_outside(d.dir, d.root, &path) {
            Picture::Outside
        } else {
            load_picture(ui.ctx(), path.clone(), d.max_side)
        };
        d.pictures.insert(path.clone(), picture);
    }
    if let Some(Picture::Outside) = d.pictures.get(&path) {
        let why = [t!("This file is outside the open folder.").to_owned()];
        if placeholder(ui, d, name, &path.display().to_string(), &why, t!("Show picture"), link) {
            let picture = load_picture(ui.ctx(), path.clone(), d.max_side);
            d.pictures.insert(path, picture);
        }
        return;
    }
    file_picture(ui, d, alt, &path, link);
}

/// A picture on the web: nothing is fetched until **Load picture** is clicked.
fn web_picture(ui: &mut egui::Ui, d: &mut Draw, alt: &str, url: &str, link: Option<&str>) {
    let name = if alt.is_empty() { "picture" } else { alt };
    let Some(host) = web_pictures::host(url) else {
        return note(ui, d, format!("[{name}: {url}]"), None);
    };
    let state = d.web.entry(url.to_owned()).or_insert_with(|| match web_pictures::kept(url) {
        Some(path) => Web::Kept(path),
        None => Web::Away,
    });
    if let Web::Fetching(rx) = state
        && let Ok(result) = rx.try_recv()
    {
        *state = match result {
            Ok(path) => Web::Kept(path),
            Err(why) => Web::Failed(why),
        };
    }
    let mut why = vec![t!("Loading it contacts {host}.", host = host)];
    match state {
        Web::Kept(path) => {
            let path = path.clone();
            let (ctx, max_side) = (ui.ctx().clone(), d.max_side);
            d.pictures.entry(path.clone()).or_insert_with(|| load_picture(&ctx, path.clone(), max_side));
            return file_picture(ui, d, alt, &path, link);
        }
        Web::Fetching(_) => return note(ui, d, t!("[{name}: loading from {host}…]", name = name, host = host), None),
        Web::Failed(error) => why.push(t!("It couldn't be loaded: {error}", error = error)),
        Web::Away => {}
    }
    if placeholder(ui, d, name, url, &why, t!("Load picture"), link) {
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ui.ctx());
        let address = url.to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(web_pictures::fetch(&address));
            wake();
        });
        d.web.insert(url.to_owned(), Web::Fetching(rx));
    }
}

/// A picture being read from a file, or read.
fn file_picture(ui: &mut egui::Ui, d: &mut Draw, alt: &str, path: &Path, link: Option<&str>) {
    let name = if alt.is_empty() { "picture" } else { alt };
    let ctx = ui.ctx().clone();
    let Some(entry) = d.pictures.get_mut(path) else { return };
    if let Picture::Loading(rx) = entry
        && let Ok(result) = rx.try_recv()
    {
        *entry = match result {
            Ok((image, size)) => {
                let texture = ctx.load_texture(path.display().to_string(), image, egui::TextureOptions::LINEAR);
                Picture::Ready(texture, size)
            }
            Err(why) => Picture::Failed(why),
        };
    }
    match entry {
        Picture::Loading(_) | Picture::Outside => note(ui, d, format!("[{name}: loading…]"), None),
        Picture::Failed(why) => {
            let why = if path.exists() { why.clone() } else { t!("no such file").to_owned() };
            note(ui, d, format!("[{name}: {why}]"), Some(path.display().to_string()));
        }
        Picture::Ready(texture, natural) => {
            let width = natural.x.min(ui.available_width());
            let size = egui::vec2(width, natural.y * width / natural.x.max(1.0));
            let sense = if link.is_some() { Sense::click() } else { Sense::hover() };
            let response = ui.add(egui::Image::new((texture.id(), size)).sense(sense));
            let address = link.map(|l| shown_address(d, l));
            let mut about = alt.to_owned();
            if let Some(address) = &address {
                let _ = write!(about, "{}{address}", if alt.is_empty() { "" } else { "\n" });
            }
            let response = if about.is_empty() { response } else { response.on_hover_text(about) };
            if response.hovered() && address.is_some() {
                d.hovered = address;
            }
            if let Some(link) = link
                && response.clicked()
            {
                d.clicked = Some(link.to_owned());
            }
        }
    }
}

fn code_block(ui: &mut egui::Ui, d: &mut Draw, lang: &str, text: &str, salt: usize) {
    let pal = theme::colors();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (lang, text, theme_generation()).hash(&mut hasher);
    let key = hasher.finish();
    if d.code.len() > MAX_CODE_CACHE {
        d.code.clear();
    }
    let spans = d
        .code
        .entry(key)
        .or_insert_with(|| (!lang.is_empty()).then(|| coiman_core::language::highlight::snippet(lang, text)).flatten());
    let font = FontId::monospace(d.size * 0.92);
    let mut job = LayoutJob::default();
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            job.append("\n", 0.0, egui::TextFormat::simple(font.clone(), pal.text));
        }
        let colored = spans.as_ref().and_then(|s| s.get(n));
        let mut rest = line.chars();
        for span in colored.into_iter().flatten() {
            let piece: String = rest.by_ref().take(span.len).collect();
            let format = egui::TextFormat {
                italics: span.italic,
                ..egui::TextFormat::simple(font.clone(), theme::c32(span.color))
            };
            job.append(&piece, 0.0, format);
        }
        job.append(&rest.collect::<String>(), 0.0, egui::TextFormat::simple(font.clone(), pal.text));
    }
    egui::Frame::new().fill(pal.hover_bg).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let small = FontId::proportional(d.size * 0.75);
            ui.label(egui::RichText::new(lang).font(small.clone()).color(pal.text_dim));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                // Says "Copied" for a moment.
                let id = ui.scope_id().with(("md_copied", salt));
                let now = ui.input(|i| i.time);
                let copied = ui.data(|data| data.get_temp::<f64>(id)).is_some_and(|at| now - at < 1.5);
                let label = egui::RichText::new(if copied { t!("Copied") } else { t!("Copy") }).font(small);
                if ui.add(egui::Button::new(label).small()).on_hover_text(t!("Copy the code")).clicked() {
                    ui.ctx().copy_text(text.to_owned());
                    ui.data_mut(|data| data.insert_temp(id, now));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(1600));
                }
            });
        });
        egui::ScrollArea::horizontal().id_salt(("md_code", salt)).show(ui, |ui| {
            ui.add(egui::Label::new(job).extend());
        });
    });
}

/// Light or dark diagrams, by the editor's background.
fn diagram_look() -> coiman_core::language::mermaid::Look {
    if !theme::colors().dark {
        coiman_core::language::mermaid::Look::Light
    } else {
        coiman_core::language::mermaid::Look::Dark
    }
}

/// Draws a PlantUML diagram: SVG from PlantUML, then pixels.
fn draw_plantuml(text: &str, dark: bool) -> Result<(egui::ColorImage, egui::Vec2), String> {
    use coiman_core::language::plantuml;
    let runner = plantuml::find().ok_or_else(plantuml::missing)?;
    let svg = plantuml::svg(&runner, text, dark)?;
    let (size, pixels, natural) = crate::app::views::svg_preview::draw(&svg)?;
    Ok((egui::ColorImage::from_rgba_premultiplied(size, &pixels), egui::vec2(natural[0], natural[1])))
}

/// Draws a Mermaid (or PlantUML) diagram in the background; the picture, and its size in points.
fn draw_diagram(ctx: &egui::Context, text: String, ppp: f32, plantuml: bool) -> Picture {
    let (tx, rx) = mpsc::channel();
    let wake = repaint(ctx);
    let look = diagram_look();
    std::thread::spawn(move || {
        if plantuml {
            let dark = !matches!(look, coiman_core::language::mermaid::Look::Light);
            let _ = tx.send(draw_plantuml(&text, dark));
            wake();
            return;
        }
        let drawn = coiman_core::language::mermaid::png(&text, look, ppp).and_then(|png| {
            let image =
                image::load_from_memory_with_format(&png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            let rgba = image.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let natural = egui::vec2(size[0] as f32 / ppp, size[1] as f32 / ppp);
            Ok((egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), natural))
        });
        let _ = tx.send(drawn);
        wake();
    });
    Picture::Loading(rx)
}

/// A ```mermaid (or ```plantuml) block as its diagram. While an edit is drawn, the last
/// picture stays; a diagram that can't be drawn shows its text and why.
fn diagram_block(ui: &mut egui::Ui, d: &mut Draw, plantuml: bool, text: &str, salt: usize) {
    let pal = theme::colors();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (text, plantuml, diagram_look(), d.ppp.to_bits(), theme_generation()).hash(&mut hasher);
    let key = hasher.finish();
    let ctx = ui.ctx().clone();
    if d.diagrams.len() > MAX_DIAGRAMS {
        let keep: std::collections::HashSet<u64> = d.shown_diagrams.values().copied().collect();
        d.diagrams.retain(|k, _| keep.contains(k));
    }
    let ppp = d.ppp;
    let entry = d.diagrams.entry(key).or_insert_with(|| draw_diagram(&ctx, text.to_owned(), ppp, plantuml));
    if let Picture::Loading(rx) = entry
        && let Ok(result) = rx.try_recv()
    {
        *entry = match result {
            Ok((image, size)) => Picture::Ready(ctx.load_texture("diagram", image, egui::TextureOptions::LINEAR), size),
            Err(why) => Picture::Failed(why),
        };
    }
    let now = match &d.diagrams[&key] {
        Picture::Loading(_) => None,
        _ => Some(key),
    };
    if let Some(k) = now {
        d.shown_diagrams.insert(salt, k);
    }
    let showing = now.or_else(|| d.shown_diagrams.get(&salt).copied().filter(|k| d.diagrams.contains_key(k)));
    match showing.and_then(|k| d.diagrams.get(&k)) {
        Some(Picture::Ready(texture, natural)) => {
            let width = natural.x.min(ui.available_width());
            let size = egui::vec2(width, natural.y * width / natural.x.max(1.0));
            ui.add(egui::Image::new((texture.id(), size)));
        }
        Some(Picture::Failed(why)) => {
            let why = why.clone();
            let (lang, name) = if plantuml { ("plantuml", "PlantUML") } else { ("mermaid", "Mermaid") };
            code_block(ui, d, lang, text, salt);
            ui.label(
                egui::RichText::new(t!("{name}: {why}", name = name, why = why))
                    .font(FontId::proportional(d.size * 0.9))
                    .color(pal.bracket_unexpected),
            );
        }
        _ => {
            ui.label(
                egui::RichText::new(t!("[drawing the diagram…]"))
                    .font(FontId::proportional(d.size * 0.9))
                    .color(pal.text_dim),
            );
        }
    }
}

fn theme_generation() -> u64 {
    coiman_core::appearance::theme::generation()
}

/// Columns as wide as their text when it fits, else shared out by how much each wants,
/// never narrower than its longest word.
fn column_widths(natural: &[f32], least: &[f32], room: f32) -> Vec<f32> {
    let total: f32 = natural.iter().sum();
    if total <= room {
        return natural.to_vec();
    }
    let floor: f32 = least.iter().sum();
    if floor >= room {
        return least.to_vec();
    }
    let want: f32 = natural.iter().zip(least).map(|(n, l)| n - l).sum::<f32>().max(1.0);
    natural.iter().zip(least).map(|(n, l)| l + (n - l) / want * (room - floor)).collect()
}

fn table(
    ui: &mut egui::Ui,
    d: &mut Draw,
    align: &[Cell],
    header: &[Vec<Inline>],
    rows: &[Vec<Vec<Inline>>],
    salt: usize,
) {
    const PAD: f32 = 8.0;
    let pal = theme::colors();
    let columns = header.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if columns == 0 {
        return;
    }
    let lines: Vec<(bool, &[Vec<Inline>])> =
        std::iter::once((true, header)).chain(rows.iter().map(|r| (false, r.as_slice()))).collect();
    let (mut natural, mut least) = (vec![0.0f32; columns], vec![0.0f32; columns]);
    for (head, cells) in &lines {
        for (c, cell) in cells.iter().enumerate().take(columns) {
            let job = layout(ui, d, cell, d.size, *head).job;
            let wide = ui.fonts_mut(|f| f.layout_job(job)).size().x;
            // Never narrower than its longest word, so words aren't broken.
            let font = FontId::proportional(d.size);
            let words: Vec<Inline> = cell.iter().filter(|i| !matches!(i, Inline::Math { .. })).cloned().collect();
            let formula = cell
                .iter()
                .filter_map(|i| match i {
                    Inline::Math { tex, display } => d.formulas.get(ui.ctx(), tex, *display, d.size, pal.text),
                    _ => None,
                })
                .map(|f| f.width)
                .fold(0.0, f32::max);
            let word = markdown::plain(&words)
                .split_whitespace()
                .map(|w| ui.fonts_mut(|f| f.layout_no_wrap(w.to_owned(), font.clone(), egui::Color32::WHITE)).size().x)
                .fold(formula, f32::max);
            natural[c] = natural[c].max(wide);
            least[c] = least[c].max(word.min(wide));
        }
    }
    let room = ui.available_width() - PAD * 2.0 * columns as f32;
    let widths = column_widths(&natural, &least, room.max(0.0));
    let total = widths.iter().sum::<f32>() + PAD * 2.0 * columns as f32;
    egui::ScrollArea::horizontal().id_salt(("md_table", salt)).show(ui, |ui| {
        for (r, (head, cells)) in lines.iter().enumerate() {
            let laid: Vec<_> = (0..columns)
                .map(|c| {
                    let empty = Vec::new();
                    let mut laid = layout(ui, d, cells.get(c).unwrap_or(&empty), d.size, *head);
                    laid.job.wrap.max_width = widths[c].max(1.0);
                    (ui.fonts_mut(|f| f.layout_job(laid.job.clone())), laid)
                })
                .collect();
            let height = laid.iter().map(|(g, _)| g.size().y).fold(0.0, f32::max) + PAD;
            let (rect, response) = ui.allocate_exact_size(egui::vec2(total, height), Sense::hover());
            let fill = if *head { Some(pal.widget_bg) } else { (r % 2 == 0).then(|| pal.hover_bg.gamma_multiply(0.5)) };
            if let Some(fill) = fill {
                ui.painter().rect_filled(rect, 0.0, fill);
            }
            let mut x = rect.left();
            for cell in cells.iter() {
                scroll_here(d, cell, &response);
            }
            for (c, (galley, laid)) in laid.into_iter().enumerate() {
                let cell_width = widths[c] + PAD * 2.0;
                let slack = widths[c] - galley.size().x;
                let shift = match align.get(c) {
                    Some(Cell::Right) => slack,
                    Some(Cell::Center) => slack / 2.0,
                    _ => 0.0,
                };
                let pos = egui::pos2(x + PAD + shift.max(0.0), rect.top() + PAD / 2.0);
                paint_text(ui, d, pos, galley, &laid, response.id.with(c));
                x += cell_width;
                if c + 1 < columns {
                    ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, pal.border));
                }
            }
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, pal.border));
        }
    });
}

fn list(ui: &mut egui::Ui, d: &mut Draw, start: Option<u64>, items: &[Item], depth: usize, salt: usize) {
    let pal = theme::colors();
    // The whole list goes by its first item, so its marks stay in a line.
    let from_right = items.first().is_some_and(|item| blocks_read_from_right(&item.blocks));
    for (n, item) in items.iter().enumerate() {
        let room = egui::vec2(ui.available_width(), d.size * 1.3);
        ui.allocate_ui_with_layout(room, theme::row_from(from_right), |ui| {
            let marker_width = d.size * 1.6;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(marker_width, d.size * 1.3), Sense::hover());
            let aside = d.size * 0.6;
            let x = if from_right { rect.left() + aside } else { rect.right() - aside };
            let center = egui::pos2(x, rect.center().y);
            match (item.task, start) {
                (Some(done), _) => {
                    let square = egui::Rect::from_center_size(center, egui::Vec2::splat(d.size * 0.8));
                    ui.painter().rect_stroke(square, 2.0, Stroke::new(1.2, pal.text_dim), egui::StrokeKind::Inside);
                    if done {
                        let tick = [
                            square.left_center() + egui::vec2(square.width() * 0.2, 0.0),
                            square.center_bottom() - egui::vec2(0.0, square.height() * 0.25),
                            square.right_top() + egui::vec2(-square.width() * 0.2, square.height() * 0.25),
                        ];
                        ui.painter().line(tick.to_vec(), Stroke::new(1.6, pal.accent));
                    }
                    if d.editable {
                        let id = ui.scope_id().with(("md_task", salt, n));
                        let response = ui.interact(square.expand(3.0), id, Sense::click());
                        response
                            .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, done, t!("Task")));
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            d.task = Some(item.mark);
                        }
                    }
                }
                (None, Some(first)) => {
                    let number = first + n as u64;
                    let font = FontId::proportional(d.size);
                    if from_right {
                        let at = egui::pos2(rect.left() + 4.0, rect.center().y);
                        ui.painter().text(at, egui::Align2::LEFT_CENTER, format!(".{number}"), font, pal.text_dim);
                    } else {
                        let at = egui::pos2(rect.right() - 4.0, rect.center().y);
                        ui.painter().text(at, egui::Align2::RIGHT_CENTER, format!("{number}."), font, pal.text_dim);
                    }
                }
                (None, None) => {
                    let radius = d.size * 0.16;
                    match depth % 3 {
                        0 => {
                            ui.painter().circle_filled(center, radius, pal.text_dim);
                        }
                        1 => {
                            ui.painter().circle_stroke(center, radius, Stroke::new(1.0, pal.text_dim));
                        }
                        _ => {
                            let square = egui::Rect::from_center_size(center, egui::Vec2::splat(radius * 2.0));
                            ui.painter().rect_filled(square, 0.0, pal.text_dim);
                        }
                    }
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                blocks(ui, d, &item.blocks, depth + 1, salt * 31 + n);
            });
        });
    }
}

/// An alert's mark and color.
fn callout_look(kind: Callout) -> (&'static str, Color32) {
    let dark = theme::colors().dark;
    let pick = |on_dark: u32, on_light: u32| {
        let [_, r, g, b] = (if dark { on_dark } else { on_light }).to_be_bytes();
        Color32::from_rgb(r, g, b)
    };
    match kind {
        Callout::Note => ("ℹ", pick(0x4493F8, 0x0969DA)),
        Callout::Tip => ("💡", pick(0x3FB950, 0x1A7F37)),
        Callout::Important => ("❗", pick(0xAB7DF8, 0x8250DF)),
        Callout::Warning => ("⚠", pick(0xD29922, 0x9A6700)),
        Callout::Caution => ("⛔", pick(0xF85149, 0xCF222E)),
    }
}

/// Blocks beside a line: a quote, or an alert with its title.
fn quote(ui: &mut egui::Ui, d: &mut Draw, callout: Option<Callout>, inner: &[Block], depth: usize, salt: usize) {
    let look = callout.map(callout_look);
    let from_right = blocks_read_from_right(inner);
    let margin = if from_right {
        egui::Margin { right: 14, ..Default::default() }
    } else {
        egui::Margin { left: 14, ..Default::default() }
    };
    let response = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        if let (Some(kind), Some((icon, color))) = (callout, look) {
            let title = egui::RichText::new(format!("{icon} {}", kind.title()));
            ui.label(title.font(FontId::proportional(d.size)).color(color));
        }
        blocks(ui, d, inner, depth, salt);
    });
    let r = response.response.rect;
    let color = look.map_or(theme::colors().border, |l| l.1);
    let x = if from_right { r.right() - 3.0 } else { r.left() + 3.0 };
    ui.painter().vline(x, r.y_range(), Stroke::new(3.0, color));
    ui.add_space(4.0);
}

/// `<details>`: its summary, and the rest when it's open.
fn details(
    ui: &mut egui::Ui,
    d: &mut Draw,
    open: bool,
    (summary, inner): (&[Inline], &[Block]),
    depth: usize,
    salt: usize,
) {
    use egui::collapsing_header::{CollapsingState, paint_default_icon};
    let id = egui::Id::unique(("md_details", salt, markdown::plain(summary)));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open);
    // What a link leads to may be in here.
    if d.scroll_to.as_deref().is_some_and(|a| markdown::has_anchor(inner, a)) {
        state.set_open(true);
    }
    let has_links = summary.iter().any(|i| matches!(i, Inline::Text(_, s) if s.link.is_some()));
    let row = ui.horizontal_top(|ui| {
        let (rect, arrow) = ui.allocate_exact_size(egui::Vec2::splat(d.size * 1.3), Sense::click());
        paint_default_icon(ui, state.openness(ui.ctx()), &arrow.clone().with_new_rect(rect.shrink(d.size * 0.3)));
        ui.vertical(|ui| paragraph(ui, d, summary, d.size, false));
        arrow
    });
    let mut clicked = row.inner.clicked();
    if !has_links {
        clicked |= ui.interact(row.response.rect, id.with("summary"), Sense::click()).clicked();
    }
    if clicked {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        let left = egui::Margin { left: 14, ..Default::default() };
        egui::Frame::new().inner_margin(left).show(ui, |ui| blocks(ui, d, inner, depth, salt));
    });
    state.store(ui.ctx());
    ui.add_space(4.0);
}

/// The notes at the bottom, each with ways back to where it's referred to.
fn footnotes(ui: &mut egui::Ui, d: &mut Draw, notes: &[Note], salt: usize) {
    let pal = theme::colors();
    ui.separator();
    for note in notes {
        let response = ui
            .horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(d.size * 1.6, d.size * 1.3), Sense::hover());
                let at = egui::pos2(rect.right() - 4.0, rect.center().y);
                let font = FontId::proportional(d.size * 0.9);
                ui.painter().text(at, egui::Align2::RIGHT_CENTER, format!("{}.", note.number), font, pal.text_dim);
                ui.vertical(|ui| blocks(ui, d, &note.blocks, 0, salt * 31 + note.number));
            })
            .response;
        if d.scroll_to.as_deref() == Some(note.anchor().as_str()) {
            response.scroll_to_me(Some(Align::TOP));
            *d.scroll_to = None;
        }
    }
}

fn blocks(ui: &mut egui::Ui, d: &mut Draw, all: &[Block], depth: usize, salt: usize) {
    for (i, block) in all.iter().enumerate() {
        // The last block in a quote, an item or a note ends with its container: no room after it.
        d.closing = i + 1 == all.len();
        one_block(ui, d, block, i, depth, salt);
    }
    d.closing = false;
}

/// Block `i` of a list of blocks.
fn one_block(ui: &mut egui::Ui, d: &mut Draw, block: &Block, i: usize, depth: usize, salt: usize) {
    let salt = salt * 131 + i;
    // The room after a block, in proportion to the text as GitHub leaves it; less inside a list,
    // so its items keep together.
    let gap = if d.closing {
        0.0
    } else if depth > 0 {
        d.size * 0.2
    } else {
        d.size * 0.8
    };
    match block {
        Block::Heading { level, text, anchor, .. } => {
            ui.add_space(if i == 0 { 0.0 } else { d.size * 0.9 });
            let scale = [2.0, 1.6, 1.3, 1.15, 1.05, 1.0][usize::from(level.saturating_sub(1)).min(5)];
            let response = paragraph(ui, d, text, d.size * scale, true);
            if d.scroll_to.as_deref() == Some(anchor.as_str()) {
                response.scroll_to_me(Some(Align::TOP));
                *d.scroll_to = None;
            }
            if *level <= 2 {
                ui.separator();
            }
            ui.add_space(d.size * 0.3);
        }
        Block::Paragraph(text) => {
            inlines(ui, d, text);
            ui.add_space(gap);
        }
        Block::List { start, items } => {
            list(ui, d, *start, items, depth, salt);
            ui.add_space(gap);
        }
        Block::Quote(inner) => quote(ui, d, None, inner, depth, salt),
        Block::Callout { kind, blocks } => quote(ui, d, Some(*kind), blocks, depth, salt),
        Block::Details { open, summary, blocks } => details(ui, d, *open, (summary, blocks), depth, salt),
        Block::Footnotes(notes) => footnotes(ui, d, notes, salt),
        Block::Math(tex) => {
            math_block(ui, d, tex, true);
            ui.add_space(6.0);
        }
        Block::Code { lang, text } if diagram_lang(lang).is_some() => {
            diagram_block(ui, d, diagram_lang(lang) == Some(true), text, salt);
            ui.add_space(gap);
        }
        Block::Code { lang, text } => {
            code_block(ui, d, lang, text, salt);
            ui.add_space(gap);
        }
        Block::Rule => {
            ui.separator();
        }
        Block::Table { align, header, rows } => {
            table(ui, d, align, header, rows, salt);
            ui.add_space(gap);
        }
    }
}

/// What was clicked in Markdown text: a link, and a task's box (where its mark is).
pub(crate) struct Clicked {
    pub(crate) link: Option<String>,
    pub(crate) task: Option<usize>,
}

/// Draws Markdown text (a notebook's cell) as the preview would; returns what was clicked.
pub(crate) fn draw_markdown(
    ui: &mut egui::Ui,
    preview: &mut MdPreview,
    text: &str,
    dir: Option<&Path>,
    root: Option<&Path>,
    size: f32,
    salt: usize,
) -> Clicked {
    let mut d = Draw::new(ui, preview, size, dir, root, true);
    for (i, block) in markdown::parse(text).iter().enumerate() {
        one_block(ui, &mut d, block, i, 0, salt * 10_000 + i);
    }
    Clicked { link: d.clicked, task: d.task }
}

/// Where the link under the pointer leads, at the bottom of the preview as browsers show it.
fn address_strip(ui: &egui::Ui, page: egui::Rect, address: &str) {
    let pal = theme::colors();
    let mut job = LayoutJob::simple_singleline(address.to_owned(), FontId::proportional(12.0), pal.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((page.width() - 16.0).max(40.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let size = galley.size() + egui::vec2(12.0, 6.0);
    let rect = egui::Rect::from_min_size(egui::pos2(page.left(), page.bottom() - size.y), size);
    let painter = ui.painter().with_clip_rect(page);
    painter.rect(rect, 3.0, pal.widget_bg, Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
    painter.galley(rect.min + egui::vec2(6.0, 3.0), galley, pal.text);
}

impl CodeApp {
    /// Shows Mermaid text rendered, in a Markdown draft with one ```mermaid block; the draft
    /// the last preview made is reused while it's open and unsaved.
    pub(crate) fn preview_mermaid(&mut self, text: &str) {
        let markdown = format!("```mermaid\n{text}```\n");
        // The draft the last preview made, if it's still open and hasn't been saved.
        let draft = self
            .md_preview
            .forced
            .and_then(|uid| self.docs.iter().position(|doc| doc.uid == uid && doc.path.is_none()));
        match draft {
            Some(i) => {
                self.docs[i].buffer.replace_all(&markdown, coiman_core::editor::buffer::Selection::cursor(0));
                self.active = i;
            }
            None => {
                self.untitled_counter += 1;
                let doc = crate::document::Document::untitled_with(self.untitled_counter, &markdown);
                self.add_doc(doc);
            }
        }
        self.md_preview.open = true;
        self.md_preview.forced = Some(self.docs[self.active].uid);
    }

    pub(crate) fn toggle_markdown_preview(&mut self) {
        if self.active_is_markdown() {
            self.md_preview.open = !self.md_preview.open;
        } else {
            self.status = Some(t!("Open a Markdown, Mermaid or PlantUML file to preview it").to_owned());
        }
    }

    pub(crate) fn active_is_markdown(&self) -> bool {
        self.docs.get(self.active).is_some_and(|doc| is_markdown(doc) || self.md_preview.forced == Some(doc.uid))
    }

    /// The preview panel, to the right of the editor, for a Markdown file.
    pub(crate) fn markdown_preview(&mut self, ui: &mut egui::Ui) {
        if !self.md_preview.open || !self.active_is_markdown() {
            return;
        }
        let doc = &self.docs[self.active];
        let (uid, version) = (doc.uid, doc.buffer.version());
        if self.md_preview.parsed.as_ref().is_none_or(|p| (p.0, p.1) != (uid, version)) {
            // Another file's pictures aren't kept: they can be large.
            if self.md_preview.parsed.as_ref().is_some_and(|p| p.0 != uid) {
                self.md_preview.pictures.clear();
                self.md_preview.web.clear();
            }
            let blocks = if doc.large {
                Vec::new()
            } else if is_mermaid(doc) {
                vec![Block::Code { lang: "mermaid".to_owned(), text: doc.text() }]
            } else if is_plantuml(doc) {
                vec![Block::Code { lang: "plantuml".to_owned(), text: doc.text() }]
            } else {
                markdown::parse(&doc.text())
            };
            self.md_preview.parsed = Some((uid, version, blocks));
        }
        let large = doc.large;
        let dir = doc.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        let size = self.settings.workbench.ui_font_size + 1.0;
        let half = ui.available_width() / 2.0;
        // The outline (or anything) going to a heading brings it into view here too.
        let line = doc.buffer.char_to_line(doc.buffer.primary().head);
        let editable = !doc.buffer.read_only;
        let parsed = self.md_preview.parsed.take();
        let preview = &mut self.md_preview;
        let blocks = parsed.as_ref().map_or(&[][..], |p| p.2.as_slice());
        if preview.followed.replace((uid, line)) != Some((uid, line))
            && let Some(anchor) = markdown::heading_at(blocks, line)
        {
            preview.scroll_to = Some(anchor.to_owned());
        }
        if preview.scroll_to.as_deref().is_some_and(|a| !markdown::has_anchor(blocks, a)) {
            preview.scroll_to = None;
        }
        let root = self.explorer.root.clone();
        let mut heights = std::mem::take(&mut preview.heights);
        let mut heights_for = preview.heights_for;
        let mut d = Draw::new(ui, preview, size, dir.as_deref(), root.as_deref(), editable);
        egui::Panel::right("markdown_preview")
            .resizable(true)
            .default_size(half)
            .size_range(200.0..=(half * 2.0 - 200.0).max(200.0))
            .frame(egui::Frame::new().fill(theme::colors().editor_bg).inner_margin(14.0))
            .show(ui, |ui| {
                let page = ui.max_rect();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
                    if large {
                        ui.label(t!("This file is too large to preview."));
                    }
                    let shown = parsed.as_ref().map_or(&[][..], |p| p.2.as_slice());
                    // Heights are known for this text at this width: blocks out of view only take their room.
                    let key = (uid, version, ui.available_width().round() as i32);
                    let known = heights_for == key && heights.len() == shown.len() && d.scroll_to.is_none();
                    heights.resize(shown.len(), 0.0);
                    let top = ui.cursor().top();
                    let margin = viewport.height();
                    for (i, block) in shown.iter().enumerate() {
                        let y = ui.cursor().top() - top;
                        let away = y + heights[i] < viewport.top() - margin || y > viewport.bottom() + margin;
                        if known && away {
                            ui.add_space(heights[i]);
                        } else {
                            let before = ui.cursor().top();
                            one_block(ui, &mut d, block, i, 0, 0);
                            heights[i] = ui.cursor().top() - before;
                        }
                    }
                    heights_for = key;
                });
                if let Some(address) = &d.hovered {
                    address_strip(ui, page, address);
                }
            });
        let (clicked, task) = (d.clicked.take(), d.task.take());
        self.md_preview.heights = heights;
        self.md_preview.heights_for = heights_for;
        self.md_preview.parsed = parsed;
        if let Some(mark) = task {
            let doc = &mut self.docs[self.active];
            let text = doc.text();
            if let Some((range, new)) = markdown::toggle_task(&text, mark) {
                let at = text[..range.start].chars().count();
                doc.buffer.apply_edits(vec![(at, at + 1, new.to_owned())]);
            }
        }
        if let Some(url) = clicked {
            let root = self.explorer.root.clone();
            self.follow_markdown_link(ui.ctx(), &url, dir.as_deref(), root.as_deref());
        }
    }

    /// A web address opens in the browser, `#part` scrolls the preview, and a file opens here.
    pub(crate) fn follow_markdown_link(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        dir: Option<&Path>,
        root: Option<&Path>,
    ) {
        coiman_core::applog::info(&format!("markdown link {url}"));
        if is_remote(url) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        } else if let Some(anchor) = url.strip_prefix('#') {
            self.md_preview.scroll_to = Some(decoded(anchor).to_lowercase());
        } else if let Some(path) = local_path(dir, root, url) {
            let outside = root.is_some() && is_outside(None, root, &path);
            if path.is_file() {
                self.open_file(&path);
                if outside {
                    self.status = Some(t!("{path} is outside the open folder", path = path.display()));
                }
            } else if path.is_dir() {
                self.status = Some(t!("{path} is a folder", path = path.display()));
            } else {
                self.status = Some(t!("No file at {path}", path = path.display()));
            }
        } else {
            self.status = Some(t!("Can't open {url}", url = url));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_fit_or_share_the_room() {
        assert_eq!(column_widths(&[50.0, 100.0], &[20.0, 30.0], 400.0), [50.0, 100.0]);
        let shared = column_widths(&[100.0, 300.0], &[20.0, 40.0], 200.0);
        assert!((shared.iter().sum::<f32>() - 200.0).abs() < 0.01, "{shared:?}");
        assert!(shared[0] >= 20.0 && shared[1] > shared[0]);
        assert_eq!(column_widths(&[100.0, 300.0], &[80.0, 90.0], 100.0), [80.0, 90.0]);
    }

    #[test]
    fn files_outside_the_open_folder_are_known() {
        let base = std::env::temp_dir().join(format!("coiman-md-outside-{}", std::process::id()));
        let root = base.join("repo");
        let dir = root.join("docs");
        std::fs::create_dir_all(&dir).unwrap();
        let outside =
            |url: &str| is_outside(Some(&dir), Some(&root), &local_path(Some(&dir), Some(&root), url).unwrap());
        for inside in ["a.png", "img/../a.png", "../a.png", "/docs/a.png", "x%20y.png"] {
            assert!(!outside(inside), "{inside}");
        }
        for out in ["../../a.png", "/../a.png", "..%2F..%2Fa.png", "../../../../../../../../../../../a.png"] {
            assert!(outside(out), "{out}");
        }
        // A whole path names a place on the disk on Windows (`C:/...`). Elsewhere a link starting
        // with `/` is from the open folder, as on a website.
        #[cfg(windows)]
        {
            let elsewhere = base.join("repo2").join("a.png");
            assert!(outside(&elsewhere.display().to_string().replace('\\', "/").replace(' ', "%20")));
        }
        // With no folder open, the file's own folder is what's open.
        assert!(!is_outside(Some(&dir), None, &dir.join("a.png")));
        assert!(is_outside(Some(&dir), None, &root.join("a.png")));
        // A link on the disk inside the folder may lead out of it.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", root.join("away")).unwrap();
            assert!(outside("../away/hosts"));
        }
        #[cfg(windows)]
        {
            let (link, to) = (root.join("away"), base.join("elsewhere"));
            std::fs::create_dir_all(&to).unwrap();
            let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&to).output();
            if made.is_ok_and(|m| m.status.success()) {
                assert!(outside("../away/a.png"));
                std::fs::remove_dir(&link).unwrap();
            }
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The preview drawn without a window.
    fn draw_headless(text: &str, frames: usize) -> (egui::Context, MdPreview) {
        let ctx = egui::Context::default();
        let mut preview = MdPreview::default();
        for _ in 0..frames {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 2000.0));
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                draw_markdown(ui, &mut preview, text, None, None, 14.0, 0);
            });
            output.textures_delta.clear();
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        (ctx, preview)
    }

    #[test]
    fn everything_draws_and_nothing_is_fetched() {
        let doc = "# H $x^2$\n\nEuler $e^{i\\pi}$ and $\\nope$ text[^1] H<sub>2</sub>O\n\n$$\\int_0^1 \\frac{a}{b}$$\n\n```math\n\\sqrt{x}\n```\n\n```rust\nfn main() {}\n```\n\n| a | $b$ |\n|:-:|--:|\n| 1 | $\\frac12$ |\n\n- [ ] one\n- [x] two\n\n> [!WARNING]\n> careful\n\n> plain\n\n<details open><summary>S</summary>\n\ninside\n\n</details>\n\n![p](https://example.invalid/a.png)\n![q](../../out.png)\n\n[^1]: A note.\n";
        let (_, preview) = draw_headless(doc, 12);
        assert!(matches!(preview.web.get("https://example.invalid/a.png"), Some(Web::Away)));
        assert_eq!(preview.web.len(), 1);
        assert!(preview.pictures.is_empty());
    }

    #[test]
    fn a_click_on_a_box_says_which_task() {
        let text = "- [ ] one\n- [x] two\n";
        let ctx = egui::Context::default();
        let mut preview = MdPreview::default();
        let mut marks = std::collections::BTreeSet::new();
        for y in (2..60).step_by(4) {
            let at = egui::pos2(16.0, y as f32);
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            for events in [vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)], vec![]] {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0));
                let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    marks.extend(draw_markdown(ui, &mut preview, text, None, None, 14.0, 0).task);
                });
                output.textures_delta.clear();
            }
        }
        assert_eq!(marks.into_iter().collect::<Vec<_>>(), [3, 13]);
    }

    #[test]
    fn a_formula_takes_its_width_and_sits_on_the_line() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 400.0));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            let holder = holder_width(ui);
            assert!(holder > 0.05 && holder < 1.0, "{holder}");
            let line = baseline(ui, 14.0);
            assert!(line > 1.0 && line < 8.0, "{line}");
            for width in [20.0, 333.0] {
                let mut job = LayoutJob::default();
                job.append("ab ", 0.0, egui::TextFormat::simple(FontId::proportional(14.0), Color32::WHITE));
                let format = egui::TextFormat {
                    font_id: FontId::proportional(width / holder),
                    line_height: Some(40.0),
                    valign: Align::Center,
                    ..Default::default()
                };
                job.append(HOLDER, 0.0, format);
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                let row = &galley.rows[0];
                assert!((row.glyphs[3].advance_width - width).abs() < 1.0, "{}", row.glyphs[3].advance_width);
                assert!((row.size.y - 40.0).abs() < 1.0, "{}", row.size.y);
                assert_eq!(row.glyphs.len(), 4);
            }
        });
        output.textures_delta.clear();
    }

    #[test]
    fn link_paths_are_decoded_and_relative_to_the_file() {
        let dir = Path::new("/docs");
        let root = Path::new("/repo");
        assert_eq!(local_path(Some(dir), None, "a%20b.md#part"), Some(PathBuf::from("/docs/a b.md")));
        assert_eq!(local_path(Some(dir), None, "#only"), None);
        assert_eq!(local_path(None, None, "x.md"), None);
        assert_eq!(local_path(Some(dir), None, "data:image/png;base64,AAA"), None);
        // Starting with `/`: from the open folder, as on GitHub.
        assert_eq!(local_path(Some(dir), Some(root), "/guide/a.md"), Some(PathBuf::from("/repo/guide/a.md")));
        // Network paths would connect to another computer: never.
        for network in ["//attacker.example/share/a.png", "\\\\attacker\\share\\a.png", "%2F%2Fhost/share/a.png"] {
            assert_eq!(local_path(Some(dir), Some(root), network), None, "{network}");
        }
        assert_eq!(decoded("caf%C3%A9%zz%2"), "café%zz%2");
        assert!(is_remote("HTTPS://x"));
        assert!(!is_remote("img/a.png"));
    }
}
