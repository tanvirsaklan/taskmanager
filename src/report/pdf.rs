//! A small PDF writer: A4 pages, the built-in Helvetica fonts, text, rectangles and lines.
//! No fonts are embedded, so only Latin characters can be shown; others print as "?".

pub const PAGE_W: f64 = 595.0;
pub const PAGE_H: f64 = 842.0;
pub const MARGIN: f64 = 40.0;
pub const CONTENT_W: f64 = PAGE_W - 2.0 * MARGIN;
const BOTTOM: f64 = PAGE_H - 52.0;

pub type Rgb = (f64, f64, f64);
pub const BLACK: Rgb = (0.1, 0.1, 0.12);
pub const GREY: Rgb = (0.42, 0.44, 0.48);
pub const LIGHT: Rgb = (0.92, 0.93, 0.95);
pub const RULE: Rgb = (0.78, 0.80, 0.84);

/// Helvetica advance widths for the characters 32 to 126, in 1/1000 em.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Keeps what the standard fonts can show (ASCII and Latin-1); everything else becomes "?".
pub fn latin(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\n' | '\r' | '\t' => ' ',
            ' '..='~' => c,
            '\u{A0}'..='\u{FF}' => c,
            '\u{2013}' | '\u{2014}' => '-',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            _ => '?',
        })
        .collect()
}

pub fn text_width(s: &str, size: f64, bold: bool) -> f64 {
    let units: f64 = latin(s)
        .chars()
        .map(|c| {
            if (' '..='~').contains(&c) {
                f64::from(WIDTHS[c as usize - 32])
            } else {
                556.0
            }
        })
        .sum();
    units / 1000.0 * size * if bold { 1.07 } else { 1.0 }
}

/// Shortens text with "..." so that it fits `max` points.
pub fn fit(s: &str, size: f64, bold: bool, max: f64) -> String {
    let s = latin(s);
    if text_width(&s, size, bold) <= max {
        return s;
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>().trim_end().to_string() + "...";
        if text_width(&t, size, bold) <= max {
            return t;
        }
    }
    String::new()
}

/// Bytes of a PDF string literal in WinAnsi encoding.
fn literal(s: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in latin(s).chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push(b'\\');
                out.push(c as u8);
            }
            _ => out.push(c as u32 as u8),
        }
    }
    out.push(b')');
    out
}

#[derive(Clone, Copy)]
pub struct Col {
    pub title: &'static str,
    pub width: f64,
    pub right: bool,
}

pub struct Doc {
    pages: Vec<Vec<u8>>,
    /// Distance of the cursor from the top of the page.
    pub y: f64,
}

impl Default for Doc {
    fn default() -> Self {
        Doc::new()
    }
}

impl Doc {
    pub fn new() -> Doc {
        Doc {
            pages: vec![Vec::new()],
            y: MARGIN,
        }
    }

    pub fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = MARGIN;
    }

    /// Starts a new page unless `h` points still fit on this one.
    pub fn ensure(&mut self, h: f64) {
        if self.y + h > BOTTOM {
            self.new_page();
        }
    }

    pub fn gap(&mut self, h: f64) {
        self.y += h;
    }

    fn put(&mut self, bytes: &[u8]) {
        if let Some(p) = self.pages.last_mut() {
            p.extend_from_slice(bytes);
        }
    }

    /// Draws text with its baseline `y` points from the top of the page.
    pub fn text_at(&mut self, x: f64, y: f64, size: f64, bold: bool, color: Rgb, s: &str) {
        let head = format!(
            "BT /{} {:.2} Tf {:.3} {:.3} {:.3} rg {:.2} {:.2} Td ",
            if bold { "F2" } else { "F1" },
            size,
            color.0,
            color.1,
            color.2,
            x,
            PAGE_H - y
        );
        self.put(head.as_bytes());
        self.put(&literal(s));
        self.put(b" Tj ET\n");
    }

    /// Right-aligned text that ends at `x_right`.
    pub fn text_right(&mut self, x_right: f64, y: f64, size: f64, bold: bool, color: Rgb, s: &str) {
        let w = text_width(s, size, bold);
        self.text_at(x_right - w, y, size, bold, color, s);
    }

    pub fn rect(&mut self, x: f64, y_top: f64, w: f64, h: f64, color: Rgb) {
        let s = format!(
            "{:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f\n",
            color.0,
            color.1,
            color.2,
            x,
            PAGE_H - y_top - h,
            w.max(0.0),
            h.max(0.0)
        );
        self.put(s.as_bytes());
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgb) {
        let s = format!(
            "{:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n",
            color.0,
            color.1,
            color.2,
            width,
            x1,
            PAGE_H - y1,
            x2,
            PAGE_H - y2
        );
        self.put(s.as_bytes());
    }

    pub fn heading(&mut self, s: &str, size: f64) {
        self.ensure(size * 3.0);
        self.gap(size * 0.8);
        self.y += size;
        self.text_at(MARGIN, self.y, size, true, BLACK, s);
        self.gap(size * 0.5);
    }

    /// Wrapped text across the page width.
    pub fn paragraph(&mut self, s: &str, size: f64) {
        let line_h = size * 1.4;
        let mut line = String::new();
        for word in latin(s).split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && text_width(&candidate, size, false) > CONTENT_W {
                self.line_of(&line, size, line_h);
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            self.line_of(&line, size, line_h);
        }
        self.gap(size * 0.6);
    }

    fn line_of(&mut self, s: &str, size: f64, line_h: f64) {
        self.ensure(line_h);
        self.y += line_h;
        self.text_at(MARGIN, self.y - line_h * 0.25, size, false, BLACK, s);
    }

    /// A table with a shaded header that repeats on every page, and an optional bold last row.
    pub fn table(&mut self, cols: &[Col], rows: &[Vec<String>], total: Option<Vec<String>>) {
        const ROW_H: f64 = 14.0;
        const SIZE: f64 = 8.5;
        let draw_row = |doc: &mut Doc, cells: &[String], bold: bool, shade: Option<Rgb>| {
            doc.ensure(ROW_H);
            if let Some(c) = shade {
                doc.rect(MARGIN, doc.y, CONTENT_W, ROW_H, c);
            }
            let base = doc.y + ROW_H - 4.0;
            let mut x = MARGIN;
            for (col, cell) in cols.iter().zip(cells) {
                let text = fit(cell, SIZE, bold, col.width - 8.0);
                if col.right {
                    doc.text_right(x + col.width - 4.0, base, SIZE, bold, BLACK, &text);
                } else {
                    doc.text_at(x + 4.0, base, SIZE, bold, BLACK, &text);
                }
                x += col.width;
            }
            doc.y += ROW_H;
        };
        let header: Vec<String> = cols.iter().map(|c| c.title.to_string()).collect();
        self.ensure(ROW_H * 3.0);
        draw_row(self, &header, true, Some(RULE));
        for (i, r) in rows.iter().enumerate() {
            if self.y + ROW_H > BOTTOM {
                self.new_page();
                draw_row(self, &header, true, Some(RULE));
            }
            draw_row(self, r, false, (i % 2 == 1).then_some(LIGHT));
        }
        if let Some(t) = total {
            let y = self.y;
            self.line(MARGIN, y, MARGIN + CONTENT_W, y, 0.8, GREY);
            draw_row(self, &t, true, None);
        }
        self.gap(8.0);
    }

    /// Adds page numbers and returns the finished file.
    pub fn finish(mut self, title: &str) -> Vec<u8> {
        let n = self.pages.len();
        for i in 0..n {
            let label = format!("Page {} of {}", i + 1, n);
            let w = text_width(&label, 8.0, false);
            let s = format!(
                "BT /F1 8.00 Tf {:.3} {:.3} {:.3} rg {:.2} {:.2} Td ",
                GREY.0,
                GREY.1,
                GREY.2,
                PAGE_W - MARGIN - w,
                28.0
            );
            let p = &mut self.pages[i];
            p.extend_from_slice(s.as_bytes());
            p.extend_from_slice(&literal(&label));
            p.extend_from_slice(b" Tj ET\n");
        }
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets: Vec<usize> = Vec::new();
        let mut object = |out: &mut Vec<u8>, body: &[u8]| {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
        object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
        object(
            &mut out,
            format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).as_bytes(),
        );
        object(
            &mut out,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        );
        object(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
        let mut info = b"<< /Title ".to_vec();
        info.extend_from_slice(&literal(title));
        info.extend_from_slice(b" /Producer (Task Manager) >>");
        object(&mut out, &info);
        for (i, page) in self.pages.iter().enumerate() {
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                PAGE_W as u32,
                PAGE_H as u32,
                7 + 2 * i
            );
            object(&mut out, page_obj.as_bytes());
            let mut stream = format!("<< /Length {} >>\nstream\n", page.len()).into_bytes();
            stream.extend_from_slice(page);
            stream.extend_from_slice(b"endstream");
            object(&mut out, &stream);
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
        );
        for o in &offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                offsets.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}
