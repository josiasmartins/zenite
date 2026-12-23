//! Escrita de JSON, só o necessário para falar com a interface.

pub fn texto(s: &str) -> String {
    let mut saida = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => saida.push_str("\\\""),
            '\\' => saida.push_str("\\\\"),
            '\n' => saida.push_str("\\n"),
            '\r' => saida.push_str("\\r"),
            '\t' => saida.push_str("\\t"),
            c if (c as u32) < 0x20 => saida.push_str(&format!("\\u{:04x}", c as u32)),
            c => saida.push(c),
        }
    }
    saida.push('"');
    saida
}

/// Os valores já devem ser JSON válido.
pub fn objeto(campos: &[(&str, String)]) -> String {
    let corpo: Vec<String> = campos
        .iter()
        .map(|(chave, valor)| format!("{}:{valor}", texto(chave)))
        .collect();
    format!("{{{}}}", corpo.join(","))
}

pub fn lista<I: IntoIterator<Item = String>>(itens: I) -> String {
    format!("[{}]", itens.into_iter().collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escapa_caracteres_especiais() {
        assert_eq!(texto("a\"b\\c\nd\u{1}"), r#""a\"b\\c\nd\u0001""#);
    }

    #[test]
    fn monta_objetos_e_listas() {
        let o = objeto(&[("a", "1".into()), ("b", lista(["2".into(), "3".into()]))]);
        assert_eq!(o, r#"{"a":1,"b":[2,3]}"#);
    }
}
