//! The minimal PDF checker of task 2.1 (test-only): parses the output of [`super::pdf`] and
//! fails on anything a reader would trip over — no header, a `startxref` that does not point
//! at an xref table, an offset that does not point at `N 0 obj`, a page count that does not
//! match `/Count`, a page without a content stream or with a wrong `/Length`, unbalanced
//! `q`/`Q`. Written for the tests because `qpdf` is not in the sandbox; the tests also run
//! `qpdf --check` when `which qpdf` finds it, and say so when they skip it.

use std::process::Command;

/// What a checked file holds.
#[derive(Debug)]
pub struct Checked {
    /// The number of pages (`/Count`, and the number of pages found).
    pub pages: usize,
    /// The content stream of every page, in order.
    pub page_contents: Vec<Vec<u8>>,
}

/// Check `bytes`; `Err` carries what is wrong.
pub fn check(bytes: &[u8]) -> Result<Checked, String> {
    if !bytes.starts_with(b"%PDF-1.") {
        return Err("no %PDF-1.x header".into());
    }
    // startxref: the offset of the xref table.
    let tail = tail_of(bytes, 1024);
    let at = find(tail, b"startxref").ok_or("no startxref")?;
    let after = &tail[at + b"startxref".len()..];
    let xref_off = parse_uint(after).ok_or("startxref has no offset")? as usize;
    let xref = bytes
        .get(xref_off..)
        .ok_or("startxref points past the end")?;
    if !xref.starts_with(b"xref") {
        return Err("startxref does not point at xref".into());
    }

    // The xref table: "0 N", then N entries of 20 bytes.
    let mut r = Reader::new(xref);
    r.word(b"xref")?;
    r.whitespace();
    let first: i64 = r.int().ok_or("xref has no start index")?;
    if first != 0 {
        return Err("xref does not start at object 0".into());
    }
    r.whitespace();
    let count: i64 = r.int().ok_or("xref has no entry count")?;
    if count < 1 {
        return Err("xref has no entries".into());
    }
    let mut offsets: Vec<Option<usize>> = Vec::new();
    for _ in 0..count {
        r.whitespace();
        let offset: i64 = r
            .fixed(10)
            .ok_or_else(|| format!("xref entry {} has no offset", offsets.len()))?;
        r.whitespace();
        let _gen: i64 = r.fixed(5).ok_or("xref entry has no generation")?;
        r.whitespace();
        let kind = r
            .byte()
            .ok_or_else(|| format!("xref entry {} has no type", offsets.len()))?;
        r.whitespace();
        match kind {
            b'f' => offsets.push(None),
            b'n' => {
                if offset < 0 || offset as usize >= bytes.len() {
                    return Err(format!("xref entry {} points past the end", offsets.len()));
                }
                offsets.push(Some(offset as usize));
            }
            other => return Err(format!("xref entry {} has type {other:?}", offsets.len())),
        }
    }
    // Every used offset points at its own "N 0 obj".
    for (i, offset) in offsets.iter().enumerate() {
        if let Some(offset) = offset {
            let head = &bytes[*offset..];
            let mut r = Reader::new(head);
            let n: i64 = r.int().ok_or_else(|| format!("object {i} has no number"))?;
            if n as usize != i {
                return Err(format!("xref entry {i} points at object {n}"));
            }
            r.whitespace();
            r.word(b"0").map_err(|e| format!("object {i}: {e}"))?;
            r.whitespace();
            r.word(b"obj").map_err(|e| format!("object {i}: {e}"))?;
        }
    }

    // Before the first object there are only comments (the header and the binary marker).
    let first = offsets.iter().flatten().min().copied().unwrap_or(0);
    if bytes[..first]
        .split(|b| *b == b'\n')
        .any(|line| !line.is_empty() && line[0] != b'%')
    {
        return Err("bytes that are not a comment before the first object".into());
    }

    // The trailer: /Size and /Root.
    let trailer_at = find(&bytes[xref_off..], b"trailer")
        .map(|p| xref_off + p)
        .ok_or("no trailer")?;
    let mut r = Reader::new(&bytes[trailer_at..]);
    r.word(b"trailer")?;
    r.whitespace();
    let fields = dict(&mut r)?;
    let size: i64 = field(&fields, "/Size").ok_or("trailer has no /Size")?;
    if size as usize != offsets.len() {
        return Err(format!(
            "trailer /Size {size} does not match the xref table ({} entries)",
            offsets.len()
        ));
    }
    let root: i64 = field(&fields, "/Root").ok_or("trailer has no /Root")?;

    // The page tree from the root.
    let root_obj = object_at(bytes, &offsets, root as usize)?;
    let mut r = Reader::new(root_obj);
    r.whitespace();
    let root_fields = dict(&mut r)?;
    let pages: i64 = field(&root_fields, "/Pages").ok_or("catalog has no /Pages")?;
    let pages_obj = object_at(bytes, &offsets, pages as usize)?;
    let mut r = Reader::new(pages_obj);
    r.whitespace();
    let pages_fields = dict(&mut r)?;
    let kids: Vec<i64> = array(&pages_fields, "/Kids").ok_or("page tree has no /Kids")?;
    let count: i64 = field(&pages_fields, "/Count").ok_or("page tree has no /Count")?;
    if count as usize != kids.len() {
        return Err(format!(
            "page tree /Count {count} does not match {} kids",
            kids.len()
        ));
    }

    let mut page_contents = Vec::new();
    for (i, kid) in kids.iter().enumerate() {
        let page_obj = object_at(bytes, &offsets, *kid as usize)?;
        let mut r = Reader::new(page_obj);
        r.whitespace();
        let page_fields = dict(&mut r)?;
        let type_name =
            field_str(&page_fields, "/Type").ok_or_else(|| format!("page {i} has no /Type"))?;
        if type_name != "/Page" {
            return Err(format!("page {i} is a {type_name}, not a /Page"));
        }
        let contents: i64 =
            field(&page_fields, "/Contents").ok_or_else(|| format!("page {i} has no /Contents"))?;
        let stream_obj = object_at(bytes, &offsets, contents as usize)?;
        let mut r = Reader::new(stream_obj);
        r.whitespace();
        let fields = dict(&mut r)?;
        let length: i64 =
            field(&fields, "/Length").ok_or_else(|| format!("page {i} content has no /Length"))?;
        // After the dictionary: "stream", one line end, exactly `length` bytes, a line end,
        // "endstream".
        r.whitespace();
        r.word(b"stream").map_err(|e| format!("page {i}: {e}"))?;
        if r.peek() == Some(b'\r') {
            r.byte();
        }
        if r.peek() == Some(b'\n') {
            r.byte();
        }
        let start = r.pos;
        let end = start
            .checked_add(length as usize)
            .ok_or("page content /Length is too large")?;
        // The positions are within `stream_obj`, not the whole file.
        let content = stream_obj
            .get(start..end)
            .ok_or_else(|| format!("page {i} content is shorter than /Length {length}"))?;
        if !stream_obj[end..].starts_with(b"\nendstream") {
            return Err(format!(
                "page {i}: /Length {length} does not end at endstream"
            ));
        }
        // Every font the page selects is a resource of the page, or of the page tree it inherits.
        let fonts = sub_dict(&page_fields, "/Resources")
            .or_else(|| sub_dict(&pages_fields, "/Resources"))
            .and_then(|r| sub_dict(r, "/Font"));
        for name in fonts_used(content) {
            let object = fonts
                .and_then(|f| field(f, &name))
                .ok_or_else(|| format!("page {i} uses the font {name}, not in its /Resources"))?;
            object_at(bytes, &offsets, object as usize)?;
        }
        balanced_qQ(content).map_err(|e| format!("page {i} content: {e}"))?;
        page_contents.push(content.to_vec());
    }

    Ok(Checked {
        pages: page_contents.len(),
        page_contents,
    })
}

/// The operators `q` and `Q` balance in `content`: never more `Q` than `q`, none left at the
/// end. String literals are skipped (a `q` inside a text string is not an operator).
#[allow(non_snake_case)] // the operators are literally `q` and `Q`
pub fn balanced_qQ(content: &[u8]) -> Result<(), String> {
    let mut depth: i32 = 0;
    for token in tokens(content) {
        match token {
            Token::Str(_) => {}
            Token::Op(b"q") => depth += 1,
            Token::Op(b"Q") => {
                depth -= 1;
                if depth < 0 {
                    return Err("Q without q".into());
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("q left open at the end of the stream".into());
    }
    Ok(())
}

/// The text strings of the `Tj` operators of a content stream, in order, unescaped.
pub fn text_strings(content: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut last_str: Option<Vec<u8>> = None;
    for token in tokens(content) {
        match token {
            Token::Str(raw) => last_str = Some(unescape(raw)),
            Token::Op(b"Tj") => {
                if let Some(s) = last_str.take() {
                    out.push(s);
                }
            }
            _ => {}
        }
    }
    out
}

/// Undo the PDF string escaping (`\\`, `\(`, `\)`, and the octal forms the writer never makes).
fn unescape(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'\\' && i + 1 < raw.len() {
            out.push(raw[i + 1]);
            i += 2;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    out
}

enum Token<'a> {
    Str(&'a [u8]),
    Op(&'a [u8]),
}

/// Split a content stream into string and operator tokens (numbers and names are dropped: the
/// checker only needs `q`, `Q`, `Tj` and the strings around them).
fn tokens(content: &[u8]) -> impl Iterator<Item = Token<'_>> + '_ {
    let mut pos = 0;
    std::iter::from_fn(move || {
        while pos < content.len() && content[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= content.len() {
            return None;
        }
        if content[pos] == b'(' {
            // A string: to the matching ")" honouring "\" escapes.
            let start = pos + 1;
            let mut depth = 1;
            let mut end = start;
            while end < content.len() {
                match content[end] {
                    b'\\' => end += 1,
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                end += 1;
            }
            let raw = &content[start..end.min(content.len())];
            pos = (end + 1).min(content.len());
            return Some(Token::Str(raw));
        }
        let start = pos;
        while pos < content.len() && !content[pos].is_ascii_whitespace() && content[pos] != b'(' {
            pos += 1;
        }
        Some(Token::Op(&content[start..pos]))
    })
}

/// The result of `qpdf --check`: it ran and passed, it is not installed, or it failed.
pub enum Qpdf {
    Passed,
    Missing,
    Failed(String),
}

/// Run `qpdf --check` on `bytes` (through a temporary file). [`Qpdf::Missing`] when `qpdf` is
/// not installed: the test says so and goes on.
pub fn qpdf_check(bytes: &[u8]) -> Qpdf {
    let dir = std::env::temp_dir().join(format!(
        "paperchess-pdfcheck-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("check.pdf");
    std::fs::write(&file, bytes).unwrap();
    let out = Command::new("qpdf").arg("--check").arg(&file).output();
    std::fs::remove_dir_all(&dir).ok();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Qpdf::Missing,
        Err(e) => Qpdf::Failed(e.to_string()),
        Ok(out) => {
            if out.status.success() {
                Qpdf::Passed
            } else {
                Qpdf::Failed(format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stderr),
                    String::from_utf8_lossy(&out.stdout)
                ))
            }
        }
    }
}

// ---- a small reader over the parts of a PDF ----

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    fn byte(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn whitespace(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn word(&mut self, w: &[u8]) -> Result<(), String> {
        if self.b[self.pos..].starts_with(w) {
            self.pos += w.len();
            Ok(())
        } else {
            Err(format!(
                "expected {:?} at {}",
                String::from_utf8_lossy(w),
                self.pos
            ))
        }
    }

    /// A run of `n` ASCII digits (exactly: the next `n` bytes are all digits).
    fn fixed(&mut self, n: usize) -> Option<i64> {
        let slice = self.b.get(self.pos..self.pos + n)?;
        if !slice.iter().all(|b| b.is_ascii_digit()) {
            return None;
        }
        self.pos += n;
        std::str::from_utf8(slice).ok()?.parse().ok()
    }

    fn int(&mut self) -> Option<i64> {
        let start = self.pos;
        while self.b.get(self.pos).is_some_and(|b| b.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.b[start..self.pos])
            .ok()?
            .parse()
            .ok()
    }
}

enum Value {
    Num(i64),
    Name(String),
    Ref(i64),
    Array(Vec<Value>),
    Dict(Vec<(String, Value)>),
}

/// Parse a dictionary `<< … >>` into `/Key` → value pairs.
fn dict(r: &mut Reader) -> Result<Vec<(String, Value)>, String> {
    r.word(b"<<")?;
    let mut out = Vec::new();
    loop {
        r.whitespace();
        if r.b[r.pos..].starts_with(b">>") {
            r.pos += 2;
            return Ok(out);
        }
        if !r.b.get(r.pos).is_some_and(|b| *b == b'/') {
            return Err(format!(
                "a dictionary key was expected at {}: {:?}",
                r.pos,
                &r.b[r.pos.min(r.b.len())..r.b.len().min(r.pos + 20)]
            ));
        }
        // The key keeps its leading "/": the lookups compare "/Size" and so on.
        let start = r.pos;
        r.pos += 1; // over the "/"
        while r
            .b
            .get(r.pos)
            .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'/' && *b != b'>' && *b != b'[')
        {
            r.pos += 1;
        }
        let key = String::from_utf8_lossy(&r.b[start..r.pos]).into_owned();
        r.whitespace();
        out.push((key, value(r)?));
    }
}

fn value(r: &mut Reader) -> Result<Value, String> {
    r.whitespace();
    match r.peek() {
        Some(b'<') => Ok(Value::Dict(dict(r)?)),
        Some(b'[') => {
            r.pos += 1;
            let mut items = Vec::new();
            loop {
                r.whitespace();
                if r.peek() == Some(b']') {
                    r.pos += 1;
                    return Ok(Value::Array(items));
                }
                items.push(value(r)?);
            }
        }
        Some(b'/') => {
            // The name keeps its leading "/".
            let start = r.pos;
            r.pos += 1;
            while r
                .b
                .get(r.pos)
                .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'/' && *b != b'>' && *b != b'[')
            {
                r.pos += 1;
            }
            Ok(Value::Name(
                String::from_utf8_lossy(&r.b[start..r.pos]).into_owned(),
            ))
        }
        Some(_) => {
            if let Some(n) = r.int() {
                // "N 0 R"?
                let save = r.pos;
                r.whitespace();
                if r.int() == Some(0) {
                    r.whitespace();
                    if r.b[r.pos..].starts_with(b"R") {
                        r.pos += 1;
                        return Ok(Value::Ref(n));
                    }
                }
                r.pos = save;
                return Ok(Value::Num(n));
            }
            Err(format!("an unexpected byte {:?} at {}", r.peek(), r.pos))
        }
        None => Err("the file ended inside a value".into()),
    }
}

fn field(fields: &[(String, Value)], key: &str) -> Option<i64> {
    fields.iter().find_map(|(k, v)| match (k == key, v) {
        (true, Value::Num(n)) => Some(*n),
        (true, Value::Ref(n)) => Some(*n),
        _ => None,
    })
}

fn field_str<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a str> {
    fields.iter().find_map(|(k, v)| match (k == key, v) {
        (true, Value::Name(n)) => Some(n.as_str()),
        _ => None,
    })
}

fn array(fields: &[(String, Value)], key: &str) -> Option<Vec<i64>> {
    fields.iter().find_map(|(k, v)| match (k == key, v) {
        (true, Value::Array(items)) => Some(
            items
                .iter()
                .filter_map(|v| match v {
                    Value::Ref(n) => Some(*n),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    })
}

/// The bytes between `obj` and `endobj` of the object `n`, through its xref offset.
fn object_at<'a>(bytes: &'a [u8], offsets: &[Option<usize>], n: usize) -> Result<&'a [u8], String> {
    let offset = offsets
        .get(n)
        .ok_or_else(|| format!("object {n} is not in the xref table"))?
        .ok_or_else(|| format!("object {n} is free in the xref table"))?;
    let body = bytes
        .get(offset..)
        .ok_or_else(|| format!("object {n} is past the end"))?;
    let mut r = Reader::new(body);
    let found: i64 = r.int().ok_or_else(|| format!("object {n} has no number"))?;
    if found as usize != n {
        return Err(format!("object {n} is stored as object {found}"));
    }
    r.whitespace();
    r.word(b"0")
        .map_err(|_| format!("object {n} is not generation 0"))?;
    r.whitespace();
    r.word(b"obj")
        .map_err(|_| format!("object {n} has no obj"))?;
    let start = r.pos;
    let rest = &body[start..];
    let end = find(rest, b"endobj").ok_or_else(|| format!("object {n} has no endobj"))?;
    Ok(&body[start..start + end])
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The last `n` bytes of `bytes` (for the tail: `startxref` and `%%EOF`).
fn tail_of(bytes: &[u8], n: usize) -> &[u8] {
    &bytes[bytes.len().saturating_sub(n)..]
}

fn parse_uint(s: &[u8]) -> Option<u64> {
    let mut r = Reader::new(s);
    r.whitespace();
    let n = r.int()?;
    (n >= 0).then_some(n as u64)
}

fn sub_dict<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a [(String, Value)]> {
    fields.iter().find_map(|(k, v)| match (k == key, v) {
        (true, Value::Dict(d)) => Some(d.as_slice()),
        _ => None,
    })
}

/// The font names of the `Tf` operators (`/F3 28 Tf`), in order.
fn fonts_used(content: &[u8]) -> Vec<String> {
    let ops: Vec<&[u8]> = tokens(content)
        .map(|t| match t {
            Token::Op(op) => op,
            Token::Str(_) => b"".as_slice(),
        })
        .collect();
    ops.windows(3)
        .filter(|w| w[2] == b"Tf")
        .map(|w| String::from_utf8_lossy(w[0]).into_owned())
        .collect()
}
