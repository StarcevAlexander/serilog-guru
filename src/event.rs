use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Verbose,
    Debug,
    Information,
    Warning,
    Error,
    Fatal,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Verbose => "VRB",
            Level::Debug => "DBG",
            Level::Information => "INF",
            Level::Warning => "WRN",
            Level::Error => "ERR",
            Level::Fatal => "FTL",
        }
    }

    pub fn full_name(self) -> &'static str {
        match self {
            Level::Verbose => "Verbose",
            Level::Debug => "Debug",
            Level::Information => "Information",
            Level::Warning => "Warning",
            Level::Error => "Error",
            Level::Fatal => "Fatal",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl PropertyValue {
    pub fn to_display(&self) -> String {
        match self {
            PropertyValue::Str(text) => text.clone(),
            PropertyValue::Int(value) => value.to_string(),
            PropertyValue::Float(value) => {
                if value.fract() == 0.0 && value.abs() < 9e15 {
                    format!("{value:.1}")
                } else {
                    value.to_string()
                }
            }
            PropertyValue::Bool(value) => value.to_string(),
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            PropertyValue::Int(value) => Some(*value),
            _ => None,
        }
    }
}

impl From<&str> for PropertyValue {
    fn from(value: &str) -> Self {
        PropertyValue::Str(value.to_string())
    }
}

impl From<String> for PropertyValue {
    fn from(value: String) -> Self {
        PropertyValue::Str(value)
    }
}

impl From<i64> for PropertyValue {
    fn from(value: i64) -> Self {
        PropertyValue::Int(value)
    }
}

impl From<f64> for PropertyValue {
    fn from(value: f64) -> Self {
        PropertyValue::Float(value)
    }
}

impl From<bool> for PropertyValue {
    fn from(value: bool) -> Self {
        PropertyValue::Bool(value)
    }
}

#[derive(Clone)]
pub struct LogEvent {
    pub level: Level,
    pub rendered: String,
    pub template: String,
    pub properties: BTreeMap<String, PropertyValue>,
    pub timestamp_unix_ms: u128,
}

/// Renders a Serilog-style message template: `{Name}` placeholders are replaced
/// with property values; `{{` and `}}` escape literal braces.
pub fn render_template(template: &str, properties: &BTreeMap<String, PropertyValue>) -> String {
    let mut output = String::with_capacity(template.len());
    let characters: Vec<char> = template.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let current = characters[index];
        if current == '{' {
            if index + 1 < characters.len() && characters[index + 1] == '{' {
                output.push('{');
                index += 2;
                continue;
            }
            let Some(close) = (index..characters.len()).find(|at| characters[*at] == '}') else {
                output.push(current);
                index += 1;
                continue;
            };
            let name: String = characters[index + 1..close].iter().collect();
            let name = name.trim();
            if name.is_empty() {
                output.push('{');
                index += 1;
                continue;
            }
            match properties.get(name) {
                Some(value) => output.push_str(&value.to_display()),
                None => output.push_str(&format!("{{{name}}}")),
            }
            index = close + 1;
        } else if current == '}' {
            if index + 1 < characters.len() && characters[index + 1] == '}' {
                output.push('}');
                index += 2;
                continue;
            }
            output.push(current);
            index += 1;
        } else {
            output.push(current);
            index += 1;
        }
    }
    output
}

pub fn extract_properties(template: &str) -> Vec<String> {
    let mut names = Vec::new();
    let characters: Vec<char> = template.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        if characters[index] == '{' {
            if index + 1 < characters.len() && characters[index + 1] == '{' {
                index += 2;
                continue;
            }
            let Some(close) = (index..characters.len()).find(|at| characters[*at] == '}') else {
                break;
            };
            let name: String = characters[index + 1..close].iter().collect();
            let name = name.trim().to_string();
            if !name.is_empty() {
                names.push(name);
            }
            index = close + 1;
        } else {
            index += 1;
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(entries: &[(&str, PropertyValue)]) -> BTreeMap<String, PropertyValue> {
        entries
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect()
    }

    #[test]
    fn renders_named_properties() {
        let props = properties(&[
            ("User", PropertyValue::Str(String::from("Ann"))),
            ("Count", PropertyValue::Int(3)),
        ]);
        let rendered = render_template("User {User} logged in {Count} times", &props);
        assert_eq!(rendered, "User Ann logged in 3 times");
    }

    #[test]
    fn double_braces_escape() {
        let rendered = render_template(
            "{{literal}} {Value} }}",
            &properties(&[("Value", PropertyValue::Int(7))]),
        );
        assert_eq!(rendered, "{literal} 7 }");
    }

    #[test]
    fn unknown_placeholder_stays() {
        let rendered = render_template("hi {Unknown}", &BTreeMap::new());
        assert_eq!(rendered, "hi {Unknown}");
    }

    #[test]
    fn extract_lists_placeholders() {
        let names = extract_properties("{A} and {B} with {{escaped}} and {  C  }");
        assert_eq!(
            names,
            vec![String::from("A"), String::from("B"), String::from("C")]
        );
    }
}
