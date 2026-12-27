//! Settings pages (Stream Deck property inspectors) that are made with NerveDeck's shared `pi.js`, read as forms that a
//! host draws natively.
//!
//! Such a page is plain fields with attributes; the script (`nervedeck-plugins/common/ui/pi.js`, whose header documents
//! every attribute) gives them their meaning. [`read`] turns the page into a [`Form`]. It is strict: a page qualifies
//! only if its script is exactly a known `pi.js` ([`SCRIPTS`]) and every element and attribute is known. Anything else
//! is an error, and the host opens the page in a browser.
//!
//! What the host must do to behave as `pi.js` does is said with each [`Field`].

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// The versions of `pi.js` this reader knows: the FNV-1a hash of the file with its carriage returns removed, and its
/// name. A changed `pi.js` gets a new entry here once the reader (and every host) can draw what it adds.
pub const SCRIPTS: [(u64, &str); 1] = [(0x9885_404d_ecf2_c721, "pi.js 1")];

/// A page, field by field, in the order of the page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Form {
    pub fields: Vec<Field>,
}

/// One field. A field with a `name` is that setting of the action (`global`: of the plugin). When any of them changes,
/// `pi.js` sends all of them, each with what it shows (its default while nothing is saved): `setSettings` with every
/// field of the action, `setGlobalSettings` with every global one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Field {
    /// A line of text. `source`: a list of suggestions that the plugin fills (as [`Field::Choice`] does), which holds
    /// `suggestions` until it has answered. `fill`: a button beside it that asks the plugin for one value.
    Text {
        name: String,
        label: String,
        global: bool,
        value: String,
        placeholder: String,
        numeric: bool,
        source: Option<String>,
        suggestions: Vec<Choice>,
        fill: Option<Fill>,
        show_if: Option<ShowIf>,
    },
    /// A password or a token. It is never saved in settings: a change is sent to the plugin as
    /// `sendToPlugin {event: "setSecret", name: secret, value}`, and the field is empty again.
    Secret { secret: String, label: String, placeholder: String, show_if: Option<ShowIf> },
    /// On or off.
    Check { name: String, label: String, global: bool, checked: bool, show_if: Option<ShowIf> },
    /// One of a list. `source`: the plugin fills the list: it is asked with `sendToPlugin {event: source}` and answers
    /// `sendToPropertyInspector {event: source, items: [{value, label}]}`, and is asked again when a setting in
    /// `depends` changes. `default`: what is chosen while nothing is saved. A saved value that isn't among the
    /// options is shown as one.
    Choice {
        name: String,
        label: String,
        global: bool,
        options: Vec<Choice>,
        value: String,
        source: Option<String>,
        default: Option<String>,
        depends: Vec<String>,
        show_if: Option<ShowIf>,
    },
    /// Several lines of text.
    Lines { name: String, label: String, global: bool, value: String, placeholder: String, show_if: Option<ShowIf> },
    /// A button that tells the plugin `sendToPlugin {event: send}`.
    Button { send: String, label: String, show_if: Option<ShowIf> },
    /// Something to read.
    Hint { text: String, show_if: Option<ShowIf> },
    /// The plugin's status line: asked for with `sendToPlugin {event: "status"}`, and said with
    /// `sendToPropertyInspector {event: "status", text}`.
    Status { show_if: Option<ShowIf> },
    /// Fields under a title that can be folded away. Folded at first.
    Group { title: String, fields: Vec<Field> },
}

/// A button beside a text field that asks the plugin for a value: `sendToPlugin {event}`. The first item of its answer
/// (`sendToPropertyInspector {event, items}`) is put in the field, as if typed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    pub event: String,
    pub label: String,
}

/// Shown only while the setting `name` is on (a checkbox) or not empty, or, with `values`, is one of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShowIf {
    pub name: String,
    pub values: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// The FNV-1a hash of a script, with its carriage returns removed.
pub fn script_hash(script: &[u8]) -> u64 {
    script.iter().filter(|byte| **byte != b'\r').fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Read a settings page. `script`: the file a `<script src>` names, relative to the page; None when there is none.
pub fn read(page: &str, script: impl FnOnce(&str) -> Option<Vec<u8>>) -> Result<Form, String> {
    read_checked(page, |src| {
        let script = script(src).ok_or_else(|| format!("the script {src} isn't there"))?;
        let hash = script_hash(&script);
        match SCRIPTS.iter().any(|(known, _)| *known == hash) {
            true => Ok(()),
            false => Err(format!("the script {src} isn't a known pi.js ({hash:#x})")),
        }
    })
}

/// [`read`], with `check` saying whether the script that a `<script src>` names is the right one.
fn read_checked(page: &str, check: impl FnOnce(&str) -> Result<(), String>) -> Result<Form, String> {
    let nodes = parse(page)?;
    let html = single(&nodes, "html")?;
    html.only(&[("lang", Value::Any)])?;
    let [head, body] = children::<2>(html)?;
    let (head, body) = (head.named("head")?, body.named("body")?);
    let mut src = None;
    for node in elements(&head.children)? {
        match node.tag.as_str() {
            "meta" => node.only(&[("charset", Value::Any)])?,
            "link" => node.only(&[("rel", Value::Is("stylesheet")), ("href", Value::Is("pi.css"))])?,
            "script" if src.is_none() && node.children.is_empty() => {
                node.only(&[("src", Value::Any)])?;
                src = node.attr("src").map(str::to_owned);
            }
            _ => return Err(format!("<{}> isn't known in the head", node.tag)),
        }
    }
    check(&src.ok_or("the page has no script")?)?;
    let mut lists = HashMap::new();
    let mut fields = Vec::new();
    fields_of(elements(&body.children)?, false, &mut lists, &mut fields)?;
    for field in &mut fields {
        lists_of(field, &lists)?;
    }
    check_names(&fields)?;
    Ok(Form { fields })
}

/// The fields of these nodes, in order. `in_group`: they are in a `<details>`, which can't hold another.
fn fields_of(nodes: Vec<&Element>, in_group: bool, lists: &mut HashMap<String, (String, Vec<Choice>)>, fields: &mut Vec<Field>) -> Result<(), String> {
    for node in nodes {
        let show_if = node.attr("data-show-if").map(show_if).transpose()?;
        match (node.tag.as_str(), node.attr("class")) {
            ("label", Some("row")) => {
                node.only(&[("class", Value::Any), ("data-show-if", Value::Any)])?;
                let [label, control] = children::<2>(node)?;
                let label = label.named("span")?.text_only()?;
                fields.push(control_of(control, label, show_if)?);
            }
            ("div", Some("row")) => {
                node.only(&[("class", Value::Any), ("data-show-if", Value::Any)])?;
                let [label, fill] = children::<2>(node)?;
                let label = label.named("span")?.text_only()?;
                fill.named("span")?.only(&[("class", Value::Is("fill"))])?;
                let [input, button] = children::<2>(fill)?;
                let mut field = control_of(input, label, show_if)?;
                let button = button.named("button")?;
                button.only(&[("type", Value::Is("button")), ("data-fill", Value::Any), ("data-into", Value::Any), ("data-depends", Value::Any)])?;
                let (event, into) = (button.need("data-fill")?, button.need("data-into")?);
                let Field::Text { name, fill, .. } = &mut field else { return Err("a button that fills belongs beside a text field".into()) };
                if *name != into {
                    return Err(format!("the button fills {into}, not {name} beside it"));
                }
                *fill = Some(Fill { event: event.into(), label: button.text_only()? });
                fields.push(field);
            }
            ("p", Some("hint")) => {
                node.only(&[("class", Value::Any), ("data-status", Value::Empty), ("data-show-if", Value::Any)])?;
                fields.push(match node.attr("data-status") {
                    Some(_) if node.children.is_empty() => Field::Status { show_if },
                    Some(_) => return Err("a status line starts empty".into()),
                    None => Field::Hint { text: node.text_only()?, show_if },
                });
            }
            ("button", _) => {
                node.only(&[("type", Value::Is("button")), ("data-send", Value::Any), ("data-show-if", Value::Any)])?;
                fields.push(Field::Button { send: node.need("data-send")?.into(), label: node.text_only()?, show_if });
            }
            ("datalist", _) => {
                node.only(&[("id", Value::Any), ("data-source", Value::Any)])?;
                lists.insert(node.need("id")?.into(), (node.need("data-source")?.into(), options(node)?.0));
            }
            ("details", _) if !in_group => {
                node.only(&[])?;
                let mut inside = elements(&node.children)?.into_iter();
                let title = inside.next().ok_or("an empty <details>")?.named("summary")?;
                title.only(&[])?;
                let mut group = Vec::new();
                fields_of(inside.collect(), true, lists, &mut group)?;
                fields.push(Field::Group { title: title.text_only()?, fields: group });
            }
            (tag, class) => return Err(format!("<{tag}{}> isn't known", class.map(|class| format!(" class=\"{class}\"")).unwrap_or_default())),
        }
    }
    Ok(())
}

/// The field of `node`, an input, select or textarea, with the name in front of it.
fn control_of(node: &Element, label: String, show_if: Option<ShowIf>) -> Result<Field, String> {
    let global = node.attr("data-global").is_some();
    let text = |key| node.attr(key).unwrap_or_default().to_owned();
    match node.tag.as_str() {
        "input" => {
            node.only(&[
                ("name", Value::Any),
                ("type", Value::Any),
                ("value", Value::Any),
                ("placeholder", Value::Any),
                ("data-global", Value::Empty),
                ("data-secret", Value::Any),
                ("inputmode", Value::Any),
                ("list", Value::Any),
                ("checked", Value::Empty),
            ])?;
            let kind = node.attr("type").unwrap_or("text");
            if let Some(secret) = node.attr("data-secret") {
                if node.attr("name").is_some() || global || kind != "password" {
                    return Err(format!("the secret {secret} is a password field without a name"));
                }
                return Ok(Field::Secret { secret: secret.into(), label, placeholder: text("placeholder"), show_if });
            }
            let name = node.need("name")?.to_owned();
            match kind {
                "checkbox" => Ok(Field::Check { name, label, global, checked: node.attr("checked").is_some(), show_if }),
                "text" if node.attr("checked").is_none() => {
                    let numeric = match node.attr("inputmode") {
                        None => false,
                        Some("numeric" | "decimal") => true,
                        Some(other) => return Err(format!("inputmode=\"{other}\" isn't known")),
                    };
                    // The id of its list, until the lists are known.
                    let source = node.attr("list").map(str::to_owned);
                    Ok(Field::Text { name, label, global, value: text("value"), placeholder: text("placeholder"), numeric, source, suggestions: Vec::new(), fill: None, show_if })
                }
                other => Err(format!("an input of type {other} isn't known")),
            }
        }
        "select" => {
            node.only(&[("name", Value::Any), ("data-global", Value::Empty), ("data-source", Value::Any), ("data-default", Value::Any), ("data-depends", Value::Any)])?;
            let (options, chosen) = options(node)?;
            let source = node.attr("data-source").map(str::to_owned);
            let default = node.attr("data-default").map(str::to_owned);
            // What a list of its own shows first; one the plugin fills shows its default.
            let value = if source.is_some() { default.clone().unwrap_or_default() } else { chosen.unwrap_or_default() };
            let depends = node.attr("data-depends").map(|names| names.split_whitespace().map(str::to_owned).collect()).unwrap_or_default();
            Ok(Field::Choice { name: node.need("name")?.into(), label, global, options, value, source, default, depends, show_if })
        }
        "textarea" => {
            node.only(&[("name", Value::Any), ("placeholder", Value::Any), ("data-global", Value::Empty)])?;
            let value = node.children.iter().map(|child| match child {
                Node::Text(text) => Ok(text.as_str()),
                Node::Element(_) => Err("a textarea holds text only".to_owned()),
            });
            let value = value.collect::<Result<String, _>>()?;
            Ok(Field::Lines { name: node.need("name")?.into(), label, global, value, placeholder: text("placeholder"), show_if })
        }
        other => Err(format!("<{other}> isn't a field")),
    }
}

/// The options of a select or a list, and the one that is chosen at first.
fn options(node: &Element) -> Result<(Vec<Choice>, Option<String>), String> {
    let mut options = Vec::new();
    let mut chosen = None;
    for option in elements(&node.children)? {
        option.named("option")?.only(&[("value", Value::Any), ("selected", Value::Empty)])?;
        let value = option.attr("value").ok_or("<option> needs value")?.to_owned();
        if option.attr("selected").is_some() || chosen.is_none() && options.is_empty() {
            chosen = Some(value.clone());
        }
        options.push(Choice { value, label: option.text_only()? });
    }
    Ok((options, chosen))
}

/// Put in place of the id of a text field's list what fills it.
fn lists_of(field: &mut Field, lists: &HashMap<String, (String, Vec<Choice>)>) -> Result<(), String> {
    match field {
        Field::Text { source: Some(id), suggestions, .. } => {
            let (source, first) = lists.get(id.as_str()).cloned().ok_or_else(|| format!("there is no list {id}"))?;
            (*id, *suggestions) = (source, first);
        }
        Field::Group { fields, .. } => fields.iter_mut().try_for_each(|field| lists_of(field, lists))?,
        _ => {}
    }
    Ok(())
}

/// A setting is one field only, and "show if" names one that is there.
fn check_names(fields: &[Field]) -> Result<(), String> {
    fn walk<'a>(fields: &'a [Field], names: &mut Vec<&'a str>, conditions: &mut Vec<&'a str>) {
        for field in fields {
            let (name, show_if) = match field {
                Field::Text { name, show_if, .. } | Field::Check { name, show_if, .. } | Field::Choice { name, show_if, .. } | Field::Lines { name, show_if, .. } => (Some(name.as_str()), show_if),
                Field::Secret { show_if, .. } | Field::Button { show_if, .. } | Field::Hint { show_if, .. } | Field::Status { show_if } => (None, show_if),
                Field::Group { fields, .. } => {
                    walk(fields, names, conditions);
                    continue;
                }
            };
            names.extend(name);
            conditions.extend(show_if.as_ref().map(|show_if| show_if.name.as_str()));
        }
    }
    let (mut names, mut conditions) = (Vec::new(), Vec::new());
    walk(fields, &mut names, &mut conditions);
    if let Some(missing) = conditions.iter().find(|name| !names.contains(name)) {
        return Err(format!("a row is shown by {missing}, which isn't a field"));
    }
    names.sort_unstable();
    match names.windows(2).find(|pair| pair[0] == pair[1]) {
        Some(twice) => Err(format!("{} is more than one field", twice[0])),
        None => Ok(()),
    }
}

fn show_if(text: &str) -> Result<ShowIf, String> {
    let (name, values) = match text.split_once('=') {
        Some((name, values)) => (name, Some(values.split('|').map(str::to_owned).collect())),
        None => (text, None),
    };
    if name.is_empty() {
        return Err(format!("data-show-if=\"{text}\" names no field"));
    }
    Ok(ShowIf { name: name.into(), values })
}

// ── A small, strict reader of HTML ──

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Element {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}

/// What an attribute may be.
enum Value {
    Any,
    /// Present without a value.
    Empty,
    Is(&'static str),
}

impl Element {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    fn need(&self, name: &str) -> Result<&str, String> {
        self.attr(name).filter(|value| !value.is_empty()).ok_or_else(|| format!("<{}> needs {name}", self.tag))
    }

    fn named(&self, tag: &str) -> Result<&Self, String> {
        if self.tag == tag { Ok(self) } else { Err(format!("<{}> where <{tag}> belongs", self.tag)) }
    }

    /// Only these attributes, each as it may be.
    fn only(&self, allowed: &[(&str, Value)]) -> Result<(), String> {
        for (key, value) in &self.attrs {
            let Some((_, rule)) = allowed.iter().find(|(name, _)| name == key) else {
                return Err(format!("<{}> doesn't take {key}", self.tag));
            };
            let fits = match rule {
                Value::Any => true,
                Value::Empty => value.is_empty(),
                Value::Is(only) => value == only,
            };
            if !fits {
                return Err(format!("<{} {key}=\"{value}\"> isn't known", self.tag));
            }
        }
        Ok(())
    }

    /// Its text, which is all it holds.
    fn text_only(&self) -> Result<String, String> {
        let mut text = String::new();
        for child in &self.children {
            match child {
                Node::Text(part) => text.push_str(part),
                Node::Element(inner) => return Err(format!("<{}> in <{}>, which holds text only", inner.tag, self.tag)),
            }
        }
        Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// The elements among these nodes. Text between them may only be white space.
fn elements(nodes: &[Node]) -> Result<Vec<&Element>, String> {
    nodes
        .iter()
        .filter_map(|node| match node {
            Node::Element(element) => Some(Ok(element)),
            Node::Text(text) if text.trim().is_empty() => None,
            Node::Text(text) => Some(Err(format!("text \"{}\" outside a field", text.trim()))),
        })
        .collect()
}

fn single<'a>(nodes: &'a [Node], tag: &str) -> Result<&'a Element, String> {
    match elements(nodes)?.as_slice() {
        [only] => only.named(tag),
        _ => Err(format!("the page isn't one <{tag}>")),
    }
}

/// Its N elements, no more and no fewer.
fn children<const N: usize>(element: &Element) -> Result<[&Element; N], String> {
    let all = elements(&element.children)?;
    let count = all.len();
    all.try_into().map_err(|_| format!("<{}> holds {count} elements, not {N}", element.tag))
}

const VOID: [&str; 3] = ["meta", "link", "input"];
/// Their text is read as it is, up to their end tag.
const RAW: [&str; 2] = ["script", "textarea"];

fn parse(page: &str) -> Result<Vec<Node>, String> {
    let mut rest = page.trim_start_matches('\u{feff}');
    // The stack of open elements, and what is around them.
    let mut stack: Vec<Element> = vec![Element { tag: String::new(), attrs: Vec::new(), children: Vec::new() }];
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            push(&mut stack, Node::Text(decode(rest)?));
            break;
        };
        if at > 0 {
            push(&mut stack, Node::Text(decode(&rest[..at])?));
        }
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = &after[after.find("-->").ok_or("a comment that doesn't end")? + 3..];
        } else if rest[..rest.len().min(9)].eq_ignore_ascii_case("<!doctype") {
            rest = &rest[rest.find('>').ok_or("a doctype that doesn't end")? + 1..];
        } else if let Some(after) = rest.strip_prefix("</") {
            let end = after.find('>').ok_or("an end tag that doesn't end")?;
            let tag = after[..end].trim().to_ascii_lowercase();
            rest = &after[end + 1..];
            close(&mut stack, &tag)?;
        } else {
            let (element, closed, after) = open_tag(&rest[1..])?;
            rest = after;
            let tag = element.tag.clone();
            if VOID.contains(&tag.as_str()) || closed {
                push(&mut stack, Node::Element(element));
            } else if RAW.contains(&tag.as_str()) {
                let end = format!("</{tag}");
                let at = rest.to_ascii_lowercase().find(&end).ok_or_else(|| format!("<{tag}> doesn't end"))?;
                let mut element = element;
                if at > 0 {
                    element.children.push(Node::Text(decode(&rest[..at])?));
                }
                rest = &rest[at..];
                let gt = rest.find('>').ok_or("an end tag that doesn't end")?;
                rest = &rest[gt + 1..];
                push(&mut stack, Node::Element(element));
            } else {
                stack.push(element);
            }
        }
    }
    if stack.len() > 1 {
        return Err(format!("<{}> doesn't end", stack.last().map_or("", |open| open.tag.as_str())));
    }
    Ok(stack.pop().map(|root| root.children).unwrap_or_default())
}

fn push(stack: &mut [Element], node: Node) {
    if let Some(open) = stack.last_mut() {
        open.children.push(node);
    }
}

fn close(stack: &mut Vec<Element>, tag: &str) -> Result<(), String> {
    if stack.len() < 2 || stack.last().is_none_or(|open| open.tag != tag) {
        return Err(format!("</{tag}> doesn't close what is open"));
    }
    let done = stack.pop().unwrap();
    push(stack, Node::Element(done));
    Ok(())
}

/// The tag after a `<`: the element, whether it ended with `/>`, and what follows it.
fn open_tag(text: &str) -> Result<(Element, bool, &str), String> {
    let name_end = text.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).ok_or("a tag that doesn't end")?;
    if name_end == 0 {
        return Err("a < that starts no tag".into());
    }
    let tag = text[..name_end].to_ascii_lowercase();
    let mut rest = &text[name_end..];
    let mut attrs: Vec<(String, String)> = Vec::new();
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("/>") {
            return Ok((Element { tag, attrs, children: Vec::new() }, true, after));
        }
        if let Some(after) = rest.strip_prefix('>') {
            return Ok((Element { tag, attrs, children: Vec::new() }, false, after));
        }
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/')).ok_or_else(|| format!("<{tag}> doesn't end"))?;
        if end == 0 {
            return Err(format!("<{tag}> has an attribute without a name"));
        }
        let key = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let value = match rest.strip_prefix('=') {
            Some(after) => {
                let after = after.trim_start();
                let (value, next) = match after.chars().next() {
                    Some(quote @ ('"' | '\'')) => {
                        let inner = &after[1..];
                        let end = inner.find(quote).ok_or_else(|| format!("{key} of <{tag}> doesn't end"))?;
                        (&inner[..end], &inner[end + 1..])
                    }
                    _ => {
                        let end = after.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(after.len());
                        (&after[..end], &after[end..])
                    }
                };
                rest = next;
                decode(value)?
            }
            None => String::new(),
        };
        if attrs.iter().any(|(other, _)| *other == key) {
            return Err(format!("<{tag}> has {key} twice"));
        }
        attrs.push((key, value));
    }
}

fn decode(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.find(';').filter(|end| *end <= 10).ok_or("an & that starts no character")?;
        let name = &rest[..end];
        let number = |digits: &str, radix| u32::from_str_radix(digits, radix).ok().and_then(char::from_u32);
        let character = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => match name.strip_prefix('#') {
                Some(hex) if hex.starts_with(['x', 'X']) => number(&hex[1..], 16),
                Some(decimal) => number(decimal, 10),
                None => None,
            },
        };
        out.push(character.ok_or_else(|| format!("&{name}; isn't known"))?);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests;
