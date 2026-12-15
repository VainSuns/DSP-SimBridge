//! Recognize a small, explicit subset of C definitions without running a preprocessor.
use crate::model::{InitFunction, InitReturn};
use std::path::Path;

impl InitFunction {
    pub fn signature(&self) -> String {
        let ty = match self.return_type {
            InitReturn::Void => "void",
            InitReturn::Int => "int",
        };
        format!("{ty} {}(void)", self.name)
    }

    pub fn verify(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let candidates = scan(bytes);
        let mut matches = candidates.iter().filter(|f| f.name == self.name);
        if matches.next() != Some(self) || matches.next().is_some() {
            return Err(format!(
                "{} 中无法唯一匹配初始化函数 {}，请检查定义或重新选择。",
                path.display(),
                self.signature()
            ));
        }
        Ok(())
    }
}

pub fn is_c(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("c"))
}

pub fn read(path: &str) -> Result<Vec<InitFunction>, String> {
    let input = super::input_path(path, false)?;
    let bytes = std::fs::read(input).map_err(|e| format!("无法读取 {path}：{e}"))?;
    Ok(scan(&bytes))
}

pub fn recommend(functions: &[InitFunction]) -> Option<InitFunction> {
    if let [only] = functions {
        return Some(only.clone());
    }
    let mut named = functions.iter().filter(|f| {
        let name = f.name.to_ascii_lowercase();
        name == "init" || name.ends_with("_init") || name.starts_with("init_")
    });
    let first = named.next()?;
    named.next().is_none().then(|| first.clone())
}

fn definition(tokens: &[&str]) -> Option<InitFunction> {
    let tokens = tokens.strip_prefix(&["extern"]).unwrap_or(tokens);
    let (ty, name) = match tokens {
        [ty, name, "(", "void", ")"] | [ty, name, "(", ")"] => (*ty, *name),
        _ => return None,
    };
    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        || matches!(name, "main" | "pil_custom_init" | "pil_custom_result")
    {
        return None;
    }
    let return_type = match ty {
        "void" => InitReturn::Void,
        "int" => InitReturn::Int,
        _ => return None,
    };
    Some(InitFunction {
        name: name.into(),
        return_type,
    })
}

fn scan(bytes: &[u8]) -> Vec<InitFunction> {
    // Preserve non-UTF8 comments in the source copy. Only identifiers are decoded.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let joined;
    let mut src = if bytes.windows(2).any(|s| s == b"\\\n" || s == b"\\\r") {
        joined = String::from_utf8_lossy(bytes)
            .replace("\\\r\n", "")
            .replace("\\\n", "");
        joined.as_bytes()
    } else {
        bytes
    };
    let mut functions = Vec::new();
    // A preceding static declaration gives a later plain definition internal linkage.
    let mut internal = std::collections::HashSet::new();
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut conditional = 0usize;
    let mut directive = false;
    while let Some((&c, rest)) = src.split_first() {
        let start = src;
        src = rest;
        match c {
            b'\n' | b'\r' => directive = false,
            c if c.is_ascii_whitespace() => (),
            b'/' if rest.starts_with(b"/") => {
                src = &rest[rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len())..]
            }
            b'/' if rest.starts_with(b"*") => {
                let Some(end) = rest[1..].windows(2).position(|s| s == b"*/") else {
                    break;
                };
                src = &rest[end + 3..];
            }
            b'"' | b'\'' => {
                while let Some((&b, tail)) = src.split_first() {
                    src = tail;
                    if b == c {
                        break;
                    }
                    if b == b'\\' && !src.is_empty() {
                        src = &src[1..];
                    }
                }
                if !directive && depth == 0 && conditional == 0 {
                    tokens.clear();
                    tokens.push("?");
                }
            }
            b'#' if !directive => {
                directive = true;
                let word = rest
                    .trim_ascii_start()
                    .split(|b| !b.is_ascii_alphabetic())
                    .next()
                    .unwrap_or_default();
                match word {
                    b"if" | b"ifdef" | b"ifndef" => conditional += 1,
                    b"endif" => conditional = conditional.saturating_sub(1),
                    _ => (),
                }
                if !tokens.is_empty() {
                    tokens.clear();
                    tokens.push("?");
                }
            }
            _ if directive || conditional > 0 => (),
            b'{' => {
                if depth == 0 {
                    if let Some(f) = definition(&tokens) {
                        functions.push(f);
                    }
                    tokens.clear();
                }
                depth += 1;
            }
            b'}' => depth = depth.saturating_sub(1),
            _ if depth > 0 => (),
            b';' => {
                if let Some(declaration) = tokens.strip_prefix(&["static"])
                    && let Some(f) = definition(declaration)
                {
                    internal.insert(f.name);
                }
                tokens.clear();
            }
            _ if tokens.len() >= 7 => (),
            b'(' => tokens.push("("),
            b')' => tokens.push(")"),
            c if c.is_ascii_alphanumeric() || c == b'_' => {
                let len = start
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                    .count();
                tokens.push(std::str::from_utf8(&start[..len]).unwrap());
                src = &start[len..];
            }
            _ => tokens.push("?"),
        }
    }
    functions.retain(|f| !internal.contains(&f.name));
    functions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_external_parameterless_definitions_are_candidates() {
        let list = scan(
            br#"
            #define IMPL \
                void macro_fn(void) {}
            #if OFF
            void conditional(void) {}
            #endif
            // void ignored(void) {}
            void prototype(void);
            static void helper(void) {}
            static int local(void);
            int local(void) { return 1; }
            int with_arg(int x) { return x; }
            int main(void) {}
            extern int
            Setup /* comment */ (void) { char *s = "}"; return 0; }
        "#,
        );
        assert_eq!(list.len(), 1);
        assert_eq!(recommend(&list).unwrap().signature(), "int Setup(void)");
    }

    #[test]
    fn prefer_only_unambiguous_init_name() {
        assert_eq!(
            recommend(&scan(b"void A(){} void ADC_Init(void){}"))
                .unwrap()
                .name,
            "ADC_Init"
        );
        assert!(recommend(&scan(b"void Init_A(){} int B_init(void){}")).is_none());
        assert!(recommend(&scan(b"void A(){} void B(){}")).is_none());
    }
}
