const VALID_FTS_COLUMNS: &[&str] = &["title", "url", "description", "notes", "tags", "domain"];

enum RawToken {
    Phrase {
        value: String,
        column: Option<String>,
    },
    Term {
        value: String,
        column: Option<String>,
    },
    Operator(String),
}

enum ParsedClause {
    Clause(String),
    Operator(String),
}

fn is_valid_col(col: &str) -> bool {
    VALID_FTS_COLUMNS.contains(&col)
}

/// Sanitizes an arbitrary user search query into a safe SQLite FTS5 MATCH expression.
/// Supports #tags, @domains, column filters (title:react), quoted phrases, and AND/OR/NOT.
pub fn sanitize_fts_query(raw_query: &str) -> String {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut raw_tokens: Vec<RawToken> = Vec::new();
    let chars: Vec<char> = trimmed.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }

        // Check optional `col:` prefix
        let mut col_prefix: Option<String> = None;
        let mut j = i;
        while j < n && chars[j].is_ascii_alphabetic() {
            j += 1;
        }
        if j > i && j < n && chars[j] == ':' {
            let candidate: String = chars[i..j].iter().collect();
            col_prefix = Some(candidate);
            i = j + 1;
        }

        if i < n && chars[i] == '"' {
            // Quoted phrase
            i += 1;
            let mut phrase = String::new();
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    phrase.push(chars[i + 1]);
                    i += 2;
                } else if chars[i] == '"' {
                    i += 1;
                    break;
                } else {
                    phrase.push(chars[i]);
                    i += 1;
                }
            }
            let phrase = phrase.replace("\"\"", "\"").trim().to_string();
            if !phrase.is_empty() {
                if let Some(ref raw_col) = col_prefix {
                    let lower = raw_col.to_lowercase();
                    if is_valid_col(&lower) {
                        raw_tokens.push(RawToken::Phrase {
                            value: phrase,
                            column: Some(lower),
                        });
                    } else {
                        raw_tokens.push(RawToken::Phrase {
                            value: format!("{raw_col}:{phrase}"),
                            column: None,
                        });
                    }
                } else {
                    raw_tokens.push(RawToken::Phrase {
                        value: phrase,
                        column: None,
                    });
                }
            }
        } else {
            // Unquoted word
            let start = i;
            while i < n && !chars[i].is_whitespace() && chars[i] != '"' {
                i += 1;
            }
            let mut text: String = chars[start..i].iter().collect();
            let mut target_col: Option<String> = None;

            if let Some(ref raw_col) = col_prefix {
                let lower = raw_col.to_lowercase();
                if is_valid_col(&lower) {
                    target_col = Some(lower);
                } else {
                    text = format!("{raw_col}:{text}");
                }
            }

            if text.is_empty() {
                if let Some(raw_col) = col_prefix {
                    text = format!("{raw_col}:");
                }
            }

            if text == "AND" || text == "OR" || text == "NOT" {
                raw_tokens.push(RawToken::Operator(text));
            } else if !text.is_empty() {
                raw_tokens.push(RawToken::Term {
                    value: text,
                    column: target_col,
                });
            }
        }
    }

    if raw_tokens.is_empty() {
        return String::new();
    }

    let mut parsed_clauses: Vec<ParsedClause> = Vec::new();
    for idx in 0..raw_tokens.len() {
        match &raw_tokens[idx] {
            RawToken::Operator(op) => {
                let prev_ok = !parsed_clauses.is_empty()
                    && !matches!(parsed_clauses.last(), Some(ParsedClause::Operator(_)));
                let next_ok = idx + 1 < raw_tokens.len()
                    && !matches!(raw_tokens[idx + 1], RawToken::Operator(_));
                if prev_ok && next_ok {
                    parsed_clauses.push(ParsedClause::Operator(op.clone()));
                } else {
                    parsed_clauses.push(ParsedClause::Clause(format!("\"{op}\"*")));
                }
            }
            RawToken::Phrase { value, column } => {
                let escaped = value.replace('"', "\"\"");
                let clause = match column {
                    Some(c) => format!("{c}: \"{escaped}\""),
                    None => format!("\"{escaped}\""),
                };
                parsed_clauses.push(ParsedClause::Clause(clause));
            }
            RawToken::Term { value, column } => {
                let mut text = value.clone();
                let mut target_col = column.clone();

                if text.starts_with('#') && text.len() > 1 {
                    target_col = Some("tags".to_string());
                    text = text[1..].to_string();
                } else if text.starts_with('@') && text.len() > 1 {
                    target_col = Some("domain".to_string());
                    text = text[1..].to_string();
                }

                text = text
                    .trim_start_matches(['(', '[', '<', '{'])
                    .trim_end_matches([')', ']', '>', '}', '!', '?', ',', ';', '.'])
                    .trim_matches('*')
                    .replace('"', "");

                if !text.chars().any(|c| c.is_alphanumeric()) {
                    continue;
                }

                let is_prefix = text
                    .chars()
                    .last()
                    .map(|c| c.is_alphanumeric())
                    .unwrap_or(false);
                let escaped = text.replace('"', "\"\"");
                let quoted = if is_prefix {
                    format!("\"{escaped}\"*")
                } else {
                    format!("\"{escaped}\"")
                };
                let clause = match target_col {
                    Some(c) => format!("{c}: {quoted}"),
                    None => quoted,
                };
                parsed_clauses.push(ParsedClause::Clause(clause));
            }
        }
    }

    while matches!(parsed_clauses.first(), Some(ParsedClause::Operator(_))) {
        parsed_clauses.remove(0);
    }
    while matches!(parsed_clauses.last(), Some(ParsedClause::Operator(_))) {
        parsed_clauses.pop();
    }

    if parsed_clauses.is_empty() {
        return String::new();
    }

    let mut result_parts: Vec<String> = Vec::new();
    for clause in parsed_clauses {
        match clause {
            ParsedClause::Operator(op) => result_parts.push(op),
            ParsedClause::Clause(c) => {
                if let Some(last) = result_parts.last() {
                    if last != "AND" && last != "OR" && last != "NOT" {
                        result_parts.push("AND".to_string());
                    }
                }
                result_parts.push(c);
            }
        }
    }

    result_parts.join(" ")
}
