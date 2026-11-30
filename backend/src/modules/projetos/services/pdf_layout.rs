use lopdf::{Document, Object, ObjectId, content::Content};

#[derive(Clone, Copy)]
struct Matrix([f32; 6]);

impl Matrix {
    const IDENTITY: Self = Self([1., 0., 0., 1., 0., 0.]);

    fn from_operands(operands: &[Object]) -> Option<Self> {
        let [a, b, c, d, x, y] = operands else {
            return None;
        };
        Some(Self([
            a.as_float().ok()?,
            b.as_float().ok()?,
            c.as_float().ok()?,
            d.as_float().ok()?,
            x.as_float().ok()?,
            y.as_float().ok()?,
        ]))
    }

    fn compose(self, next: Self) -> Self {
        let [a, b, c, d, x, y] = self.0;
        let [e, f, g, h, u, v] = next.0;
        Self([
            a * e + c * f,
            b * e + d * f,
            a * g + c * h,
            b * g + d * h,
            a * u + c * v + x,
            b * u + d * v + y,
        ])
    }

    fn offset(self, x: f32, y: f32) -> Self {
        self.compose(Self([1., 0., 0., 1., x, y]))
    }
}

struct Span {
    x: f32,
    y: f32,
    end: f32,
    size: f32,
    text: String,
}

/// Retém a ordem visual das linhas mesmo quando o PDF pinta os títulos das
/// questões antes de pintar o corpo de cada uma.
pub fn positioned_text(document: &Document, page: ObjectId) -> Option<String> {
    let fonts = document.get_page_fonts(page).ok()?;
    let encodings = fonts
        .into_iter()
        .filter_map(|(name, font)| {
            font.get_font_encoding(document)
                .ok()
                .map(|encoding| (name, encoding))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let content = Content::decode(&document.get_page_content(page).ok()?).ok()?;
    let mut graphics = Matrix::IDENTITY;
    let mut stack = Vec::new();
    let mut line = Matrix::IDENTITY;
    let mut cursor = line;
    let mut leading = 0.;
    let mut font = None;
    let mut size = 10.;
    let mut spans = Vec::new();

    for operation in &content.operations {
        let operands = operation.operands.as_slice();
        let operator = operation.operator.as_str();
        match operator {
            "q" if stack.len() < 64 => stack.push((graphics, font, size, leading)),
            "Q" => {
                if let Some(saved) = stack.pop() {
                    (graphics, font, size, leading) = saved;
                }
            }
            "cm" => {
                if let Some(transform) = Matrix::from_operands(operands) {
                    graphics = graphics.compose(transform);
                }
            }
            "BT" => {
                line = Matrix::IDENTITY;
                cursor = line;
            }
            "Tf" => {
                if let [name, scale] = operands {
                    font = name.as_name().ok().and_then(|name| encodings.get(name));
                    size = scale.as_float().unwrap_or(10.);
                }
            }
            "Tm" => {
                if let Some(matrix) = Matrix::from_operands(operands) {
                    line = matrix;
                    cursor = line;
                }
            }
            "Td" | "TD" => {
                if let [x, y] = operands
                    && let (Ok(x), Ok(y)) = (x.as_float(), y.as_float())
                {
                    line = line.offset(x, y);
                    cursor = line;
                    if operator == "TD" {
                        leading = -y;
                    }
                }
            }
            "TL" => {
                leading = operands
                    .first()
                    .and_then(|value| value.as_float().ok())
                    .unwrap_or(0.)
            }
            "T*" => {
                line = line.offset(0., -leading);
                cursor = line;
            }
            "Tj" | "TJ" | "'" | "\"" => {
                if matches!(operator, "'" | "\"") {
                    line = line.offset(0., -leading);
                    cursor = line;
                }
                let Some(encoding) = font else { continue };
                let Some(value) = operands.last() else {
                    continue;
                };
                let values = value
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(value));
                let mut text = String::new();
                let mut advance = 0.;
                for value in values {
                    if let Ok(bytes) = value.as_str() {
                        if let Ok(decoded) = Document::decode_text(encoding, bytes) {
                            advance += decoded
                                .chars()
                                .map(|ch| if ch.is_whitespace() { 0.25 } else { 0.5 })
                                .sum::<f32>()
                                * size;
                            text.push_str(&decoded);
                        }
                    } else if let Ok(spacing) = value.as_float() {
                        advance -= spacing * size / 1000.;
                        if spacing < -160. && !text.ends_with(char::is_whitespace) {
                            text.push(' ');
                        }
                    }
                }
                let [a, b, _, _, x, y] = graphics.compose(cursor).0;
                cursor = cursor.offset(advance, 0.);
                if a > 0.
                    && b.abs() < a * 0.3
                    && [x, y, advance].into_iter().all(f32::is_finite)
                    && !text.trim().is_empty()
                {
                    spans.push(Span {
                        x,
                        y,
                        end: x + advance * a,
                        size: size * a,
                        text,
                    });
                }
            }
            _ => {}
        }
    }
    if spans.is_empty() {
        return None;
    }
    spans.sort_by(|left, right| right.y.total_cmp(&left.y));
    let mut result = String::new();
    let mut rows = spans.as_mut_slice();
    while let Some(first) = rows.first() {
        let y = first.y;
        let len = rows.partition_point(|span| y - span.y <= 2.2);
        let (row, rest) = rows.split_at_mut(len);
        row.sort_by(|left, right| left.x.total_cmp(&right.x));
        let mut end = None;
        for span in row {
            if end.is_some_and(|end| span.x - end > span.size * 0.18)
                && !result.ends_with(char::is_whitespace)
                && !span.text.starts_with(char::is_whitespace)
            {
                result.push(' ');
            }
            result.push_str(&span.text);
            end = Some(span.end);
        }
        result.push('\n');
        rows = rest;
    }
    Some(result)
}
