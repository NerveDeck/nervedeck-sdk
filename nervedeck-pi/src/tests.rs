use super::*;

fn page(body: &str) -> String {
    format!("<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <link rel=\"stylesheet\" href=\"pi.css\">\n  <script src=\"pi.js\"></script>\n</head>\n<body>\n{body}\n</body>\n</html>\n")
}

fn fields(body: &str) -> Result<Vec<Field>, String> {
    read_checked(&page(body), |src| if src == "pi.js" { Ok(()) } else { Err(src.into()) }).map(|form| form.fields)
}

fn shown(name: &str, values: Option<&[&str]>) -> Option<ShowIf> {
    Some(ShowIf { name: name.into(), values: values.map(|values| values.iter().map(|value| value.to_string()).collect()) })
}

#[test]
fn the_fields_of_a_page_are_read_in_order() {
    let body = r#"
  <label class="row"><span>Light</span><select name="light" data-source="lights" data-default="__all__" data-depends="bridge"></select></label>
  <label class="row"><span>Step (°)</span><input name="step" value="10" placeholder="10" inputmode="numeric"></label>
  <label class="row"><span>Auto start</span><input type="checkbox" name="auto" checked></label>
  <label class="row" data-show-if="auto"><span>Text</span><textarea name="text" placeholder="Now: {clipboard}"></textarea></label>
  <label class="row"><span>Mode</span><select name="mode"><option value="a">A</option><option value="b" selected>B &amp; more</option></select></label>
  <button type="button" data-send="pair">Pair bridge</button>
  <details>
  <summary>Connection</summary>
  <label class="row"><span>Bridge</span><input name="bridge" data-global placeholder="192.168.1.60"></label>
  <label class="row"><span>Password</span><input type="password" data-secret="password" placeholder="Leave empty"></label>
  <p class="hint" data-show-if="mode=a|b">Lights on this network are found&#x27;s
     automatically.</p>
  <p class="hint" data-status></p>
  </details>"#;
    let text = |name: &str, label: &str, global, value: &str, placeholder: &str, numeric| Field::Text {
        name: name.into(),
        label: label.into(),
        global,
        value: value.into(),
        placeholder: placeholder.into(),
        numeric,
        source: None,
        suggestions: vec![],
        fill: None,
        show_if: None,
    };
    let choice = |value: &str, label: &str| Choice { value: value.into(), label: label.into() };
    let group = vec![
        text("bridge", "Bridge", true, "", "192.168.1.60", false),
        Field::Secret { secret: "password".into(), label: "Password".into(), placeholder: "Leave empty".into(), show_if: None },
        Field::Hint { text: "Lights on this network are found's automatically.".into(), show_if: shown("mode", Some(&["a", "b"])) },
        Field::Status { show_if: None },
    ];
    assert_eq!(
        fields(body).unwrap(),
        vec![
            Field::Choice {
                name: "light".into(),
                label: "Light".into(),
                global: false,
                options: vec![],
                value: "__all__".into(),
                source: Some("lights".into()),
                default: Some("__all__".into()),
                depends: vec!["bridge".into()],
                show_if: None,
            },
            text("step", "Step (°)", false, "10", "10", true),
            Field::Check { name: "auto".into(), label: "Auto start".into(), global: false, checked: true, show_if: None },
            Field::Lines { name: "text".into(), label: "Text".into(), global: false, value: String::new(), placeholder: "Now: {clipboard}".into(), show_if: shown("auto", None) },
            Field::Choice {
                name: "mode".into(),
                label: "Mode".into(),
                global: false,
                options: vec![choice("a", "A"), choice("b", "B & more")],
                value: "b".into(),
                source: None,
                default: None,
                depends: vec![],
                show_if: None,
            },
            Field::Button { send: "pair".into(), label: "Pair bridge".into(), show_if: None },
            Field::Group { title: "Connection".into(), fields: group },
        ]
    );
}

#[test]
fn a_list_and_a_button_belong_to_a_text_field() {
    let body = r#"
  <label class="row"><span>App</span><input name="app" list="app-list"></label>
  <datalist id="app-list" data-source="get-open-apps"><option value="__here__">This one</option></datalist>
  <div class="row"><span>Height</span><span class="fill"><input name="h" placeholder="(keep current)"><button type="button" data-fill="get-window-h" data-into="h" data-depends="monitor">Get current</button></span></div>"#;
    let read = fields(body).unwrap();
    assert!(matches!(&read[0], Field::Text { source: Some(source), suggestions, .. } if source == "get-open-apps" && suggestions[0].value == "__here__"));
    assert!(matches!(&read[1], Field::Text { fill: Some(Fill { event, label }), .. } if event == "get-window-h" && label == "Get current"));
    assert_eq!(fields(r#"<label class="row"><span>App</span><input name="app" list="nowhere"></label>"#).unwrap_err(), "there is no list nowhere");
    let wrong = r#"<div class="row"><span>H</span><span class="fill"><input name="h"><button type="button" data-fill="x" data-into="w">Get</button></span></div>"#;
    assert_eq!(fields(wrong).unwrap_err(), "the button fills w, not h beside it");
}

#[test]
fn a_page_with_anything_unknown_is_left_to_the_browser() {
    let refused = [
        (r#"<div id="menu" hidden></div>"#, "<div> isn't known"),
        (r#"<label class="row"><span>A</span><input name="a" onclick="x()"></label>"#, "<input> doesn't take onclick"),
        (r#"<label class="row"><span>A</span><input name="a" type="range"></label>"#, "an input of type range isn't known"),
        (r#"<label class="row"><span>A <b>b</b></span><input name="a"></label>"#, "<b> in <span>, which holds text only"),
        (r#"<label class="row"><span>A</span><input name="a"><input name="b"></label>"#, "<label> holds 3 elements, not 2"),
        (r#"<label class="row"><span>A</span><input name="a"></label><label class="row"><span>B</span><input name="a"></label>"#, "a is more than one field"),
        (r#"<p class="hint" data-show-if="gone">x</p>"#, "a row is shown by gone, which isn't a field"),
        (r#"<details><summary>A</summary><details><summary>B</summary></details></details>"#, "<details> isn't known"),
        (r#"<label class="row"><span>A</span><input type="password" name="a" data-secret="a"></label>"#, "the secret a is a password field without a name"),
        ("<p class=\"hint\">a &copy; b</p>", "&copy; isn't known"),
        ("<p class=\"hint\">open", "</body> doesn't close what is open"),
        ("stray words", "text \"stray words\" outside a field"),
    ];
    for (body, why) in refused {
        assert_eq!(fields(body).unwrap_err(), why, "{body}");
    }
    let other_script = page("").replace("pi.js", "main.js");
    assert_eq!(read_checked(&other_script, |src| if src == "pi.js" { Ok(()) } else { Err(format!("not {src}")) }).unwrap_err(), "not main.js");
}

#[test]
fn only_a_known_script_counts() {
    let empty = page("");
    assert_eq!(read(&empty, |_| None).unwrap_err(), "the script pi.js isn't there");
    assert!(read(&empty, |_| Some(b"// changed".to_vec())).unwrap_err().starts_with("the script pi.js isn't a known pi.js"));
    assert_eq!(script_hash(b"a\r\nb"), script_hash(b"a\nb"), "as checked out on Windows");
}

#[test]
fn a_form_travels_as_json() {
    let form = Form { fields: fields(r#"<label class="row"><span>Auto</span><input type="checkbox" name="auto"></label>"#).unwrap() };
    let json = serde_json::to_value(&form).unwrap();
    assert_eq!(json, serde_json::json!({ "fields": [{ "kind": "check", "name": "auto", "label": "Auto", "global": false, "checked": false, "show_if": null }] }));
    assert_eq!(serde_json::from_value::<Form>(json).unwrap(), form);
}
