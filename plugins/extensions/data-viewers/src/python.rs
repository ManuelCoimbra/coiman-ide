//! What the user's own Python runs to read Parquet files and pickles, and reading what it prints.
//! No host calls: tested on its own.

/// Printed before the results, so anything else printed stays apart.
pub const MARK: &str = "COIMAN-DATA-4f1c";
/// Rows read from a Parquet file or pickle at most (and 12 MB of text).
pub const MAX_ROWS: usize = 200_000;

/// The start of both: nothing in the open folder can stand in for a module of Python's.
const START: &str = r#"
import sys
sys.path[:] = [p for p in sys.path if p not in ("", ".")]
import csv, io, math
MARK, MAX_ROWS, MAX_BYTES, MAX_COLS = "COIMAN-DATA-4f1c", 200000, 12000000, 2000
path = sys.argv[1]
out = sys.stdout.buffer
line = lambda *a: out.write(("\t".join(str(x).replace("\t", " ").replace("\r", " ").replace("\n", " ") for x in a) + "\n").encode("utf-8", "replace"))
def begin(*a):
    sys.stdout.flush()
    out.write(("\n" + MARK + "\n").encode())
    line(*a)
def fail(what, *a):
    begin(what, *a)
    out.flush()
    sys.exit(0)
def table(kind, total, names, types, rows):
    names, types = list(names)[:MAX_COLS], list(types)[:MAX_COLS]
    begin("table", kind, total)
    line(*types)
    buf = io.StringIO()
    w = csv.writer(buf, lineterminator="\n")
    w.writerow([str(n) for n in names])
    n = size = 0
    for r in rows:
        if n >= MAX_ROWS or size >= MAX_BYTES:
            break
        w.writerow(["" if v is None else v for v in list(r)[:MAX_COLS]])
        n += 1
        if buf.tell() > 65536:
            data = buf.getvalue().encode("utf-8", "replace")
            size += len(data)
            out.write(data)
            buf.seek(0); buf.truncate()
    out.write(buf.getvalue().encode("utf-8", "replace"))
    out.flush()
"#;

const PARQUET: &str = r#"
try:
    import pyarrow.parquet as pq
except ImportError:
    pq = None
try:
    if pq:
        f = pq.ParquetFile(path)
        def rows():
            names = f.schema_arrow.names[:MAX_COLS]
            for b in f.iter_batches(batch_size=2000, columns=names):
                yield from zip(*[c.to_pylist() for c in b.columns])
        table("pyarrow", f.metadata.num_rows, f.schema_arrow.names, f.schema_arrow.types, rows())
    else:
        try:
            import pandas
        except ImportError:
            fail("missing", "pyarrow or pandas")
        try:
            d = pandas.read_parquet(path)
        except ImportError:
            fail("missing", "pyarrow (or fastparquet), which pandas needs to read Parquet")
        table("pandas", len(d), d.columns, d.dtypes, d.itertuples(index=False, name=None))
except SystemExit:
    raise
except BaseException as e:
    fail("error", "%s: %s" % (type(e).__name__, e))
"#;

const PICKLE: &str = r#"
import pickle
try:
    with open(path, "rb") as f:
        v = pickle.load(f)
except ModuleNotFoundError as e:
    fail("missing", e.name or str(e))
except BaseException as e:
    fail("error", "%s: %s" % (type(e).__name__, e))
try:
    kind = type(v).__module__ + "." + type(v).__qualname__
    if hasattr(v, "to_frame") and not hasattr(v, "columns"):
        v = v.to_frame()
    if hasattr(v, "itertuples") and hasattr(v, "dtypes"):
        table(kind, len(v), ["index"] + list(v.columns), [str(v.index.dtype)] + list(v.dtypes), v.itertuples(index=True, name=None))
    elif hasattr(v, "tolist") and hasattr(v, "ndim") and v.ndim in (1, 2):
        n = v.shape[1] if v.ndim == 2 else 1
        rows = (list(r) for r in v) if v.ndim == 2 else ([x] for x in v)
        table(kind, len(v), range(n), [v.dtype] * n, rows)
    elif isinstance(v, (list, tuple)) and v and all(isinstance(x, dict) for x in v):
        names = []
        for x in v[:1000]:
            names += [k for k in x if k not in names][:MAX_COLS]
        table(kind, len(v), names, ["object"] * len(names), ([x.get(k) for k in names] for x in v))
    elif isinstance(v, (list, tuple)) and v and all(isinstance(x, (list, tuple)) for x in v):
        n = max(len(x) for x in v)
        table(kind, len(v), range(n), ["object"] * n, (list(x) + [None] * (n - len(x)) for x in v))
    elif isinstance(v, dict) and v and all(isinstance(x, (list, tuple)) for x in v.values()):
        n = max(len(x) for x in v.values())
        table(kind, n, v, ["object"] * len(v), ([x[i] if i < len(x) else None for x in v.values()] for i in range(min(n, MAX_ROWS))))
    else:
        begin("value", kind)
        out.write(repr(v)[:8000].encode("utf-8", "replace"))
        out.flush()
except BaseException as e:
    fail("error", "%s: %s" % (type(e).__name__, e))
"#;

pub fn parquet() -> String {
    format!("{START}{PARQUET}")
}

pub fn pickle() -> String {
    format!("{START}{PICKLE}")
}

#[derive(Debug, PartialEq)]
pub enum Answer<'a> {
    /// Delimited text, with what each column's type is called in Python.
    Table {
        kind: &'a str,
        total: u64,
        types: Vec<&'a str>,
        text: &'a str,
    },
    Value {
        kind: &'a str,
        text: &'a str,
    },
    Missing(&'a str),
    Error(&'a str),
}

/// What Python printed after the mark, if it got there.
pub fn answer(stdout: &str) -> Option<Answer<'_>> {
    let at = stdout.rfind(MARK)?;
    let rest = stdout[at + MARK.len()..].trim_start_matches('\r').strip_prefix('\n')?;
    let (first, rest) = rest.split_once('\n').unwrap_or((rest, ""));
    let mut parts = first.trim_end_matches('\r').split('\t');
    Some(match parts.next()? {
        "table" => {
            let (kind, total) = (parts.next()?, parts.next()?.parse().ok()?);
            let (types, text) = rest.split_once('\n')?;
            Answer::Table { kind, total, types: types.trim_end_matches('\r').split('\t').collect(), text }
        }
        "value" => Answer::Value { kind: parts.next()?, text: rest },
        "missing" => Answer::Missing(parts.next()?),
        "error" => Answer::Error(parts.next()?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let t = format!("hello\n{MARK}\ntable\tpyarrow\t9\nint64\tstring\na,b\n1,x\n");
        assert_eq!(
            answer(&t),
            Some(Answer::Table { kind: "pyarrow", total: 9, types: vec!["int64", "string"], text: "a,b\n1,x\n" })
        );
        assert_eq!(answer(&format!("{MARK}\nmissing\tpandas\n")), Some(Answer::Missing("pandas")));
        assert_eq!(answer(&format!("{MARK}\nerror\tE: x\n")), Some(Answer::Error("E: x")));
        assert_eq!(answer(&format!("{MARK}\nvalue\tint\n42")), Some(Answer::Value { kind: "int", text: "42" }));
        for bad in ["", "Traceback", MARK, "COIMAN-DATA-4f1c\ntable\tx\n", "COIMAN-DATA-4f1c\ntable\tx\tmany\ny\n"] {
            assert_eq!(answer(bad), None, "{bad}");
        }
        assert!(START.contains(MARK));
    }
}
