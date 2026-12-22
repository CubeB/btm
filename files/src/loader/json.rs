//! The JSON the loader writes: names and values are byte strings, and a byte outside
//! 0x20 to 0x7e is written as `\u00XX`.

/// A JSON value of the loader's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Json {
    Null,
    Int(i64),
    /// A string of bytes.
    Str(Vec<u8>),
    List(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
}

impl Json {
    pub(crate) fn str(text: &str) -> Json {
        Json::Str(text.as_bytes().to_vec())
    }

    pub(crate) fn bytes(bytes: &[u8]) -> Json {
        Json::Str(bytes.to_vec())
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        match self {
            Json::Null => out.extend_from_slice(b"null"),
            Json::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
            Json::Str(bytes) => write_string(bytes, out),
            Json::List(items) => {
                out.push(b'[');
                for (n, item) in items.iter().enumerate() {
                    if n > 0 {
                        out.extend_from_slice(b", ");
                    }
                    item.write(out);
                }
                out.push(b']');
            }
            Json::Object(fields) => {
                out.push(b'{');
                for (n, (name, value)) in fields.iter().enumerate() {
                    if n > 0 {
                        out.extend_from_slice(b", ");
                    }
                    write_string(name.as_bytes(), out);
                    out.extend_from_slice(b": ");
                    value.write(out);
                }
                out.push(b'}');
            }
        }
    }
}

fn write_string(bytes: &[u8], out: &mut Vec<u8>) {
    out.push(b'"');
    for &b in bytes {
        match b {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x20..=0x7e => out.push(b),
            _ => out.extend_from_slice(format!("\\u{b:04x}").as_bytes()),
        }
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::Json;

    fn text(value: &Json) -> String {
        let mut out = Vec::new();
        value.write(&mut out);
        String::from_utf8(out).unwrap_or_default()
    }

    #[test]
    fn strings_escape_quotes_backslashes_and_high_bytes() {
        assert_eq!(text(&Json::bytes(b"a\"b\\c")), r#""a\"b\\c""#);
        let high = Json::bytes(&[0x00, 0x1f, 0x7f, 0x80, 0xff]);
        assert_eq!(text(&high), r#""\u0000\u001f\u007f\u0080\u00ff""#);
    }

    #[test]
    fn integers_and_null_keep_their_types() {
        let list = Json::List(vec![Json::Int(-1), Json::Null, Json::Int(0)]);
        assert_eq!(text(&list), "[-1, null, 0]");
    }
}
