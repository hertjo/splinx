//! Window › Variables: data-driven graphics. A variable names a part of the artwork that changes from one data set
//! to the next (a text's words, an object's visibility, a linked image's file, a graph's data) and is bound to one
//! object; a data set gives every variable a value. Applying a data set writes its values into the bound objects,
//! and a batch export writes one file per data set.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a variable changes in its object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariableKind {
    /// A text object's words (a string).
    #[default]
    Text,
    /// Whether the object shows (true or false).
    Visibility,
    /// The file a placed image links to (a path).
    Image,
    /// A graph's data: `{series, categories, rows}` or CSV text as `graph.setData` takes it.
    Graph,
}

impl VariableKind {
    pub const ALL: [VariableKind; 4] = [VariableKind::Text, VariableKind::Visibility, VariableKind::Image, VariableKind::Graph];

    pub fn id(self) -> &'static str {
        match self {
            VariableKind::Text => "text",
            VariableKind::Visibility => "visibility",
            VariableKind::Image => "image",
            VariableKind::Graph => "graph",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VariableKind::Text => "Text",
            VariableKind::Visibility => "Visibility",
            VariableKind::Image => "Linked File",
            VariableKind::Graph => "Graph Data",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "text" | "string" => Some(VariableKind::Text),
            "visibility" | "visible" => Some(VariableKind::Visibility),
            "image" | "file" | "linkedfile" | "linked file" => Some(VariableKind::Image),
            "graph" | "graphdata" | "graph data" => Some(VariableKind::Graph),
            _ => None,
        }
    }
}

/// One variable: its name, what it changes and the object it is bound to (`None`: unbound).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    pub name: String,
    pub kind: VariableKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<u64>,
}

/// One data set: a name and a value per variable (by variable name; a variable without one keeps what it shows).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DataSet {
    pub name: String,
    #[serde(default)]
    pub values: serde_json::Map<String, Value>,
}

/// The document's variables and data sets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variables {
    #[serde(default)]
    pub variables: Vec<Variable>,
    #[serde(default)]
    pub data_sets: Vec<DataSet>,
    /// The data set last applied (an index into `data_sets`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<usize>,
}

impl Variables {
    pub fn is_empty(&self) -> bool {
        self.variables.is_empty() && self.data_sets.is_empty()
    }

    pub fn variable(&self, name: &str) -> Option<&Variable> {
        self.variables.iter().find(|v| v.name == name)
    }

    /// A name for a new variable or data set: `base` with the first free number (`Variable1`, `Variable2`…).
    pub fn free_name(taken: impl Fn(&str) -> bool, base: &str) -> String {
        (1u32..).map(|i| format!("{base}{i}")).find(|n| !taken(n)).unwrap_or_default()
    }
}

/// The records of CSV text (RFC 4180): fields split at commas (or `delimiter`), quoted fields may hold the
/// delimiter, line breaks and doubled quotes; CRLF or LF ends a record; an empty last line is dropped.
pub fn parse_csv(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            c if c == delimiter => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|r| !(r.len() == 1 && r[0].is_empty()));
    rows
}

/// One CSV field: quoted when it holds the delimiter, a quote or a line break.
pub fn csv_field(s: &str, delimiter: char) -> String {
    if s.contains(delimiter) || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_keeps_quoted_commas_quotes_and_line_breaks() {
        let rows = parse_csv("name,caption\r\n\"Smith, J.\",\"He said \"\"hi\"\"\nthen left\"\nLee,\n", ',');
        assert_eq!(rows, vec![vec!["name", "caption"], vec!["Smith, J.", "He said \"hi\"\nthen left"], vec!["Lee", ""]]);
        assert_eq!(csv_field("a,b", ','), "\"a,b\"");
        assert_eq!(csv_field("say \"x\"", ','), "\"say \"\"x\"\"\"");
        assert_eq!(parse_csv("a;b\n1;2", ';'), vec![vec!["a", "b"], vec!["1", "2"]]);
    }
}
