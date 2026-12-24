//! Just enough JSON to talk to Esger: one object per line.

use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Object(o) => o.iter().find(|(k, _)| k == key).map_or(&Json::Null, |(_, v)| v),
            _ => &Json::Null,
        }
    }

    pub fn text(&self) -> &str {
        if let Json::Text(s) = self { s } else { "" }
    }

    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self { l } else { &[] }
    }

    pub fn number(&self) -> Option<f64> {
        if let Json::Number(n) = self { Some(*n) } else { None }
    }

    pub fn parse(text: &str) -> Option<Json> {
        let mut p = Parser { b: text.as_bytes(), text, at: 0 };
        let value = p.value(0)?;
        p.space();
        (p.at == p.b.len()).then_some(value)
    }
}

pub fn text(s: impl Into<String>) -> Json {
    Json::Text(s.into())
}

struct Parser<'a> {
    b: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.b.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn eat(&mut self, what: &str) -> bool {
        self.space();
        let found = self.b[self.at..].starts_with(what.as_bytes());
        self.at += if found { what.len() } else { 0 };
        found
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > 32 {
            return None;
        }
        self.space();
        match self.b.get(self.at)? {
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.at += 1;
                let mut out = Vec::new();
                if self.eat("]") {
                    return Some(Json::List(out));
                }
                loop {
                    out.push(self.value(depth + 1)?);
                    if self.eat("]") {
                        return Some(Json::List(out));
                    }
                    self.eat(",").then_some(())?;
                }
            }
            b'{' => {
                self.at += 1;
                let mut out = Vec::new();
                if self.eat("}") {
                    return Some(Json::Object(out));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    self.eat(":").then_some(())?;
                    out.push((key, self.value(depth + 1)?));
                    if self.eat("}") {
                        return Some(Json::Object(out));
                    }
                    self.eat(",").then_some(())?;
                }
            }
            b't' if self.eat("true") => Some(Json::Bool(true)),
            b'f' if self.eat("false") => Some(Json::Bool(false)),
            b'n' if self.eat("null") => Some(Json::Null),
            _ => {
                let start = self.at;
                while self.b.get(self.at).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.at += 1;
                }
                self.text[start..self.at].parse().ok().map(Json::Number)
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.b.get(self.at..self.at + 4)?;
        self.at += 4;
        u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if self.b.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let stop = rest.find(['"', '\\'])?;
            out.push_str(&rest[..stop]);
            self.at += stop + 1;
            if self.b[self.at - 1] == b'"' {
                return Some(out);
            }
            let c = *self.b.get(self.at)?;
            self.at += 1;
            out.push(match c {
                b'n' => '\n',
                b't' => '\t',
                b'r' => '\r',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'"' | b'\\' | b'/' => c as char,
                b'u' => {
                    let mut code = self.hex()?;
                    if (0xd800..0xdc00).contains(&code) && self.b[self.at..].starts_with(b"\\u") {
                        self.at += 2;
                        let low = self.hex()?;
                        code = 0x10000 + ((code - 0xd800) << 10) + (low.wrapping_sub(0xdc00) & 0x3ff);
                    }
                    char::from_u32(code).unwrap_or('\u{fffd}')
                }
                _ => return None,
            });
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Json::Null => f.write_str("null"),
            Json::Bool(b) => write!(f, "{b}"),
            Json::Number(n) => write!(f, "{n}"),
            Json::Text(s) => {
                f.write_char('"')?;
                for c in s.chars() {
                    match c {
                        '"' | '\\' => write!(f, "\\{c}")?,
                        '\n' => f.write_str("\\n")?,
                        c if (c as u32) < 32 => write!(f, "\\u{:04x}", c as u32)?,
                        c => f.write_char(c)?,
                    }
                }
                f.write_char('"')
            }
            Json::List(l) => {
                f.write_char('[')?;
                for (i, v) in l.iter().enumerate() {
                    write!(f, "{}{v}", if i > 0 { "," } else { "" })?;
                }
                f.write_char(']')
            }
            Json::Object(o) => {
                f.write_char('{')?;
                for (i, (k, v)) in o.iter().enumerate() {
                    write!(f, "{}{}:{v}", if i > 0 { "," } else { "" }, text(k.as_str()))?;
                }
                f.write_char('}')
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let v = Json::parse(r#" {"a": [1, -2.5, true, null], "b\n": "x \"y\" \u00e9 \ud83d\ude00 \\", "c": {}} "#).unwrap();
        assert_eq!(v.get("b\n").text(), "x \"y\" é 😀 \\");
        assert_eq!(v.get("a").list()[1].number(), Some(-2.5));
        assert_eq!(Json::parse(&v.to_string()), Some(v));
        for bad in ["", "{", "[1,]", "\"\\", "\"\\u12", "{\"a\"}", "1 2", &"[".repeat(99)] {
            assert_eq!(Json::parse(bad), None, "{bad}");
        }
    }
}
