//! Charts and heat maps as SVG text, and as coloured characters for the panel. No host calls:
//! tested on its own.

use crate::table::date_text;

/// Series colours, told apart with the usual kinds of colour blindness; in this order, never more.
pub const SERIES: [u32; 3] = [0x2A78D6, 0xEB6834, 0x1BAF7A];
const SURFACE: &str = "#fcfcfb";
const INK: &str = "#0b0b0b";
const DIM: &str = "#52514e";
const GRID: &str = "#e4e3df";

const W: f64 = 760.0;
const H: f64 = 440.0;
const LEFT: f64 = 74.0;
const RIGHT: f64 = 18.0;
const TOP: f64 = 58.0;
const BOTTOM: f64 = 58.0;

/// A number in few characters.
pub fn short(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "nan"
        } else if x > 0.0 {
            "inf"
        } else {
            "-inf"
        }
        .into();
    }
    let a = x.abs();
    if a != 0.0 && !(1e-4..1e9).contains(&a) {
        return format!("{x:.3e}").replace("e0", "");
    }
    let digits = if a >= 1000.0 {
        1
    } else if a >= 1.0 {
        3
    } else {
        6
    };
    let t = format!("{x:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}

/// Text safe inside SVG: no markup, no control characters, not too long.
pub fn escape(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (n, c) in s.chars().enumerate() {
        if n == max {
            out.push('…');
            break;
        }
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Round numbers from `lo` to `hi`, about `n` of them.
pub fn ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return vec![lo];
    }
    let rough = span / n.max(1) as f64;
    let power = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * power).find(|s| *s >= rough).unwrap_or(10.0 * power);
    let first = (lo / step).ceil();
    let mut out = Vec::new();
    for i in 0..50 {
        let x = (first + f64::from(i)) * step;
        if x > hi + step * 1e-9 || !x.is_finite() || (i > 0 && x <= out[i as usize - 1]) {
            break;
        }
        out.push(if x.abs() < step * 1e-9 { 0.0 } else { x });
    }
    if out.is_empty() { vec![lo] } else { out }
}

/// Whole days (hours, minutes) from `lo` to `hi`, in seconds: the longest step that has two.
pub fn date_ticks(lo: f64, hi: f64) -> Vec<f64> {
    const DAY: f64 = 86_400.0;
    let steps = [60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0, 7200.0, 21_600.0, 43_200.0]
        .into_iter()
        .chain([1.0, 2.0, 7.0, 14.0, 30.0, 90.0, 180.0, 365.0, 730.0, 1825.0, 3650.0].map(|d| d * DAY));
    for step in steps.rev() {
        let (first, last) = ((lo / step).ceil(), (hi / step).floor());
        if (1.0..50.0).contains(&(last - first)) {
            return (0..=(last - first) as u32).map(|i| (first + f64::from(i)) * step).collect();
        }
    }
    // A few seconds, or centuries.
    ticks(lo, hi, 5)
}

/// What an axis holds.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Scale {
    #[default]
    Number,
    Date,
}

impl Scale {
    pub fn show(self, x: f64) -> String {
        match self {
            Scale::Number => short(x),
            Scale::Date => date_text(x),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Marks {
    /// Points joined in order; a NaN makes a gap.
    Lines,
    Points,
    /// Named bars from zero.
    Bars(Vec<String>),
    /// Bars of `x` to `x + width`, from zero.
    Histogram(f64),
}

pub struct Chart {
    pub title: String,
    pub x_name: String,
    pub y_name: String,
    pub scale: Scale,
    pub marks: Marks,
    /// Name, then points.
    pub series: Vec<(String, Vec<(f64, f64)>)>,
}

/// The smallest and largest of the finite numbers.
pub fn range(all: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    all.filter(|x| x.is_finite()).fold(None, |r, x| match r {
        None => Some((x, x)),
        Some((lo, hi)) => Some((lo.min(x), hi.max(x))),
    })
}

fn widen((lo, hi): (f64, f64)) -> (f64, f64) {
    if hi - lo > 0.0 && (hi - lo).is_finite() {
        (lo, hi)
    } else if lo == hi {
        (lo - lo.abs().max(1.0) * 0.5, hi + hi.abs().max(1.0) * 0.5)
    } else {
        (lo / 2.0, hi / 2.0)
    }
}

impl Chart {
    fn points(&self) -> impl Iterator<Item = &(f64, f64)> {
        self.series.iter().flat_map(|s| &s.1)
    }

    pub fn svg(&self) -> String {
        let (w, h) = (W - LEFT - RIGHT, H - TOP - BOTTOM);
        let bars = matches!(self.marks, Marks::Bars(_) | Marks::Histogram(_));
        // The largest numbers there are have no room around them.
        let tame = |v: f64| v.clamp(-1e300, 1e300);
        let mut ys = range(self.points().map(|p| tame(p.1))).unwrap_or((0.0, 1.0));
        if bars {
            ys = (ys.0.min(0.0), ys.1.max(0.0));
        }
        let (y0, y1) = widen(ys);
        // Room above and below, except at a bar's zero.
        let pad = (y1 - y0) * 0.05;
        let y0 = if bars && y0 == 0.0 { 0.0 } else { y0 - pad };
        let y1 = if bars && y1 == 0.0 { 0.0 } else { y1 + pad };
        let (x0, x1) = match &self.marks {
            Marks::Bars(names) => (0.0, names.len().max(1) as f64),
            Marks::Histogram(width) => {
                let (lo, hi) = range(self.points().map(|p| tame(p.0))).unwrap_or((0.0, 1.0));
                widen((lo, tame(hi + width)))
            }
            _ => widen(range(self.points().map(|p| tame(p.0))).unwrap_or((0.0, 1.0))),
        };
        let px = |x: f64| LEFT + (tame(x) - x0) / (x1 - x0) * w;
        let py = |y: f64| TOP + (y1 - tame(y)) / (y1 - y0) * h;
        // Many bars' names are turned, with room below for them.
        let turned = matches!(&self.marks, Marks::Bars(names) if w / (names.len().max(1) as f64) < 28.0);
        let tall = if turned { H + 50.0 } else { H };
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W}\" height=\"{tall}\" viewBox=\"0 0 {W} {tall}\" \
             font-family=\"sans-serif\" font-size=\"12\">\n<rect width=\"{W}\" height=\"{tall}\" fill=\"{SURFACE}\"/>\n\
             <text x=\"{LEFT}\" y=\"22\" font-size=\"15\" font-weight=\"bold\" fill=\"{INK}\">{}</text>\n",
            escape(&self.title, 90)
        );
        // Two series or more need a legend; one is named by the title.
        if self.series.len() > 1 {
            let mut x = LEFT;
            for (i, (name, _)) in self.series.iter().enumerate().take(SERIES.len()) {
                let name = escape(name, 30);
                s.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"34\" width=\"12\" height=\"12\" rx=\"2\" fill=\"#{:06x}\"/>\
                     <text x=\"{:.1}\" y=\"44\" fill=\"{DIM}\">{name}</text>\n",
                    SERIES[i],
                    x + 17.0
                ));
                x += 34.0 + name.chars().count() as f64 * 7.0;
            }
        }
        for t in ticks(y0, y1, 6) {
            let y = py(t);
            s.push_str(&format!(
                "<line x1=\"{LEFT}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"{GRID}\"/>\
                 <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"{DIM}\">{}</text>\n",
                LEFT + w,
                LEFT - 8.0,
                y + 4.0,
                short(t)
            ));
        }
        let base = TOP + h;
        if let Marks::Bars(names) = &self.marks {
            let slot = w / names.len().max(1) as f64;
            let fit = (slot / 7.0).max(1.0) as usize;
            for (i, name) in names.iter().enumerate() {
                let x = LEFT + (i as f64 + 0.5) * slot;
                if !turned {
                    s.push_str(&format!(
                        "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"{DIM}\">{}</text>\n",
                        base + 18.0,
                        escape(name, fit.saturating_sub(1).clamp(3, 24))
                    ));
                } else {
                    s.push_str(&format!(
                        "<text transform=\"translate({:.1} {:.1}) rotate(-45)\" text-anchor=\"end\" font-size=\"9\" \
                         fill=\"{DIM}\">{}</text>\n",
                        x + 3.0,
                        base + 10.0,
                        escape(name, 18)
                    ));
                }
            }
        } else {
            let at = if self.scale == Scale::Date { date_ticks(x0, x1) } else { ticks(x0, x1, 8) };
            for t in at {
                s.push_str(&format!(
                    "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"{DIM}\">{}</text>\n",
                    px(t),
                    base + 18.0,
                    self.scale.show(t)
                ));
            }
        }
        s.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"{INK}\">{}</text>\n\
             <text transform=\"translate(16 {:.1}) rotate(-90)\" text-anchor=\"middle\" fill=\"{INK}\">{}</text>\n",
            LEFT + w / 2.0,
            tall - 14.0,
            escape(&self.x_name, 60),
            TOP + h / 2.0,
            escape(&self.y_name, 40)
        ));
        let zero = py(0f64.clamp(y0, y1));
        for (i, (_, points)) in self.series.iter().enumerate().take(SERIES.len()) {
            let color = format!("#{:06x}", SERIES[i]);
            match &self.marks {
                Marks::Lines => {
                    let mut d = String::new();
                    let mut drawing = false;
                    for (x, y) in points {
                        if !x.is_finite() || !y.is_finite() {
                            drawing = false;
                            continue;
                        }
                        d.push_str(&format!("{}{:.1} {:.1}", if drawing { "L" } else { "M" }, px(*x), py(*y)));
                        drawing = true;
                    }
                    s.push_str(&format!(
                        "<path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linejoin=\"round\" \
                         stroke-linecap=\"round\"/>\n"
                    ));
                }
                Marks::Points => {
                    for (x, y) in points.iter().filter(|p| p.0.is_finite() && p.1.is_finite()) {
                        s.push_str(&format!(
                            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"{color}\" fill-opacity=\"0.75\" \
                             stroke=\"{SURFACE}\" stroke-width=\"1\"/>\n",
                            px(*x),
                            py(*y)
                        ));
                    }
                }
                Marks::Bars(_) | Marks::Histogram(_) => {
                    for (n, (x, y)) in points.iter().enumerate().filter(|(_, p)| p.1.is_finite()) {
                        let (left, right) = match &self.marks {
                            Marks::Histogram(width) => (px(*x), px(x + width)),
                            _ => (px(n as f64 + 0.15), px(n as f64 + 0.85)),
                        };
                        let top = py(*y);
                        // A gap of the surface between neighbours.
                        let wide = (right - left - 2.0).max(0.5);
                        s.push_str(&format!(
                            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{wide:.1}\" height=\"{:.1}\" rx=\"2\" \
                             fill=\"{color}\"/>\n",
                            left + 1.0,
                            top.min(zero),
                            (top - zero).abs()
                        ));
                    }
                }
            }
        }
        s.push_str("</svg>\n");
        s
    }
}

/// The colour of a value from 0 (light) to 1 (dark): one hue, evenly darker.
pub fn shade(t: f64) -> u32 {
    const RAMP: [[f64; 3]; 5] =
        [[223.0, 235.0, 250.0], [152.0, 192.0, 240.0], [66.0, 136.0, 222.0], [26.0, 86.0, 164.0], [10.0, 38.0, 84.0]];
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 } * 4.0;
    let i = (t as usize).min(3);
    let f = t - i as f64;
    (0..3).fold(0, |c, k| c << 8 | (RAMP[i][k] + (RAMP[i + 1][k] - RAMP[i][k]) * f).round() as u32)
}

/// What isn't a number is drawn in this.
pub const NO_VALUE: u32 = 0x8A8A8A;

/// A grid of values, drawn as a heat map from their smallest to their largest.
#[derive(Clone, PartialEq, Debug)]
pub struct Heat {
    pub columns: usize,
    /// Row after row; NaN for none.
    pub cells: Vec<f64>,
}

impl Heat {
    pub fn range(&self) -> Option<(f64, f64)> {
        range(self.cells.iter().copied())
    }

    fn color(&self, x: f64, (lo, hi): (f64, f64)) -> u32 {
        if !x.is_finite() {
            NO_VALUE
        } else if hi - lo > 0.0 {
            // In steps, so neighbours alike are drawn as one.
            shade(((x / 2.0 - lo / 2.0) / (hi / 2.0 - lo / 2.0) * 24.0).round() / 24.0)
        } else {
            shade(0.5)
        }
    }

    /// Each row as runs of one colour: how many cells, and which.
    pub fn runs(&self) -> Vec<Vec<(usize, u32)>> {
        let r = self.range().unwrap_or((0.0, 0.0));
        let mut out = Vec::new();
        for row in self.cells.chunks(self.columns.max(1)) {
            let mut runs: Vec<(usize, u32)> = Vec::new();
            for x in row {
                let c = self.color(*x, r);
                match runs.last_mut() {
                    Some(last) if last.1 == c => last.0 += 1,
                    _ => runs.push((1, c)),
                }
            }
            out.push(runs);
        }
        out
    }

    pub fn svg(&self, title: &str, rows_name: &str, columns_name: &str) -> String {
        let rows = self.cells.len().div_ceil(self.columns.max(1)).max(1);
        let side = (680.0 / self.columns.max(1) as f64).min(560.0 / rows as f64).clamp(1.0, 40.0);
        let (w, h) = (side * self.columns as f64, side * rows as f64);
        let (width, height) = ((w + 60.0).max(420.0), h + 120.0);
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" \
             viewBox=\"0 0 {width:.0} {height:.0}\" font-family=\"sans-serif\" font-size=\"12\" \
             shape-rendering=\"crispEdges\">\n<rect width=\"{width:.0}\" height=\"{height:.0}\" fill=\"{SURFACE}\"/>\n\
             <text x=\"40\" y=\"22\" font-size=\"15\" font-weight=\"bold\" fill=\"{INK}\">{}</text>\n",
            escape(title, 60)
        );
        for (r, runs) in self.runs().into_iter().enumerate() {
            let mut at = 0;
            for (n, c) in runs {
                s.push_str(&format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{side:.2}\" fill=\"#{c:06x}\"/>\n",
                    40.0 + at as f64 * side,
                    40.0 + r as f64 * side,
                    n as f64 * side
                ));
                at += n;
            }
        }
        // The scale, with its ends.
        let (lo, hi) = self.range().unwrap_or((0.0, 0.0));
        let y = 40.0 + h + 34.0;
        for i in 0..25 {
            s.push_str(&format!(
                "<rect x=\"{:.0}\" y=\"{y:.0}\" width=\"8\" height=\"12\" fill=\"#{:06x}\"/>\n",
                40 + i * 8,
                shade(f64::from(i) / 24.0)
            ));
        }
        s.push_str(&format!(
            "<text x=\"40\" y=\"{:.0}\" fill=\"{DIM}\">{}</text><text x=\"240\" y=\"{:.0}\" text-anchor=\"end\" \
             fill=\"{DIM}\">{}</text>\n<text x=\"40\" y=\"{:.0}\" fill=\"{INK}\">{} across</text>\n\
             <text transform=\"translate(26 {:.0}) rotate(-90)\" text-anchor=\"middle\" fill=\"{INK}\">{}</text>\n</svg>\n",
            y + 28.0,
            short(lo),
            y + 28.0,
            short(hi),
            40.0 + h + 20.0,
            escape(columns_name, 60),
            40.0 + h / 2.0,
            escape(rows_name, 30)
        ));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(marks: Marks, points: Vec<(f64, f64)>) -> Chart {
        Chart {
            title: "a <b> & \"c\"".into(),
            x_name: "x".into(),
            y_name: "y".into(),
            scale: Scale::Number,
            marks,
            series: vec![("one".into(), points)],
        }
    }

    #[test]
    fn numbers_and_ticks() {
        assert_eq!(
            [0.0, -0.0, 1.5, 1234.56, 0.00012, 2e12, f64::NAN].map(short),
            ["0", "0", "1.5", "1234.6", "0.00012", "2.000e12", "nan"]
        );
        assert_eq!(ticks(0.0, 10.0, 5), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(ticks(-1.0, 1.0, 4), [-1.0, -0.5, 0.0, 0.5, 1.0]);
        assert_eq!(ticks(3.0, 3.0, 4), [3.0]);
        let day = 86_400.0;
        assert_eq!(date_ticks(0.0, 10.0 * day), [0.0, 7.0 * day]);
        assert_eq!(date_ticks(10.0, 7300.0), [3600.0, 7200.0]);
        for (a, b) in [(0.0, 0.0), (0.0, 1e300), (-1e300, 1e300), (1e15, 1e15 + 1.0), (f64::MIN, f64::MAX)] {
            assert!((1..=50).contains(&date_ticks(a, b).len()));
        }
        for (a, b) in [(f64::MIN, f64::MAX), (1e300, 1.1e300), (0.0, 5e-324), (1e16, 1e16 + 2.0)] {
            assert!(ticks(a, b, 6).len() <= 50);
        }
    }

    #[test]
    fn charts() {
        let s = chart(Marks::Lines, vec![(0.0, 1.0), (1.0, f64::NAN), (2.0, 3.0), (3.0, 4.0)]).svg();
        assert!(s.contains("a &lt;b&gt; &amp; &quot;c&quot;"));
        assert_eq!((s.matches('M').count(), s.matches("NaN").count()), (2, 0), "a gap starts anew");
        let s = chart(Marks::Bars(vec!["p".into(), "q".into()]), vec![(0.0, 2.0), (0.0, -1.0)]).svg();
        assert!(s.contains(">p</text>") && s.matches("<rect").count() == 3);
        let s = chart(Marks::Histogram(1.0), vec![(0.0, 5.0), (1.0, 2.0)]).svg();
        assert_eq!(s.matches("<rect").count(), 3);
        let mut two = chart(Marks::Points, vec![(0.0, 1.0)]);
        two.series.push(("two".into(), vec![(1.0, 2.0)]));
        let s = two.svg();
        assert!(s.contains(">one</text>") && s.contains(">two</text>") && s.matches("<circle").count() == 2);
        // Nothing to draw, and the largest numbers there are.
        for points in [vec![], vec![(f64::MIN, f64::MAX), (f64::MAX, f64::MIN)], vec![(1.0, 1.0)]] {
            for m in [Marks::Lines, Marks::Points, Marks::Histogram(1.0), Marks::Bars(vec![])] {
                let s = chart(m, points.clone()).svg();
                assert!(s.ends_with("</svg>\n") && !s.contains("NaN"), "{s}");
            }
        }
    }

    #[test]
    fn heat_maps() {
        let h = Heat { columns: 3, cells: vec![0.0, 0.0, 10.0, 5.0, f64::NAN, 10.0] };
        assert_eq!(h.range(), Some((0.0, 10.0)));
        let runs = h.runs();
        assert_eq!(runs[0], [(2, shade(0.0)), (1, shade(1.0))]);
        assert_eq!(runs[1][1], (1, NO_VALUE));
        let s = h.svg("t", "axis 0", "axis 1");
        assert!(s.contains("axis 1 across") && s.contains(">10</text>"));
        let flat = Heat { columns: 2, cells: vec![4.0; 4] };
        assert_eq!(flat.runs()[0], [(2, shade(0.5))]);
        let huge = Heat { columns: 2, cells: vec![f64::MIN, f64::MAX] };
        assert_eq!(huge.runs()[0], [(1, shade(0.0)), (1, shade(1.0))]);
        // Darker with every step.
        let light = |c: u32| (c >> 16) + (c >> 8 & 255) + (c & 255);
        assert!((1..=24).all(|i| light(shade(f64::from(i) / 24.0)) < light(shade(f64::from(i - 1) / 24.0))));
    }
}
