//! The language server, driven by a client on its stdin and stdout.

#![expect(clippy::unwrap_used, reason = "helpers of tests are not covered by clippy.toml")]
#![expect(clippy::panic, reason = "helpers of tests are not covered by clippy.toml")]
#![expect(clippy::indexing_slicing, reason = "helpers of tests are not covered by clippy.toml")]

use std::{
    fmt::Write as _,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use lsp_server::{Message, Notification, Request, Response};
use lsp_types::{Diagnostic, NumberOrString, PublishDiagnosticsParams};
use serde_json::{Value, json};

const CONFIG_FILE: &str = "oxlint-angular-template.json";
const FAULT: &str = "{{ a == b }}";
/// Longer than any answer takes, even on a busy machine.
const TIMEOUT: Duration = Duration::from_secs(30);

/// A directory of its own for a test, with these files. Its name has to be encoded in a URI.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lsp é {name}"));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    for (path, content) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    directory
}

/// The URI of a path, written as VS Code writes it.
fn uri(path: &Path) -> String {
    let path = path.to_str().unwrap().replace('\\', "/");
    let mut uri = String::from("file:///");
    for byte in path.trim_start_matches('/').bytes() {
        match byte {
            b'/' | b'-' | b'.' | b'_' | b'~' => uri.push(char::from(byte)),
            byte if byte.is_ascii_alphanumeric() => uri.push(char::from(byte)),
            byte => write!(uri, "%{byte:02X}").unwrap(),
        }
    }
    uri
}

struct Editor {
    server: Child,
    /// `None` once the editor went away.
    stdin: Option<ChildStdin>,
    messages: Receiver<Message>,
    directory: PathBuf,
}

impl Editor {
    /// Opens `directory` in an editor that can watch files.
    fn open(directory: &Path, arguments: &[&str]) -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_oxlint-angular-template"))
            .arg("--lsp")
            .args(arguments)
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = server.stdin.take();
        let mut stdout = BufReader::new(server.stdout.take().unwrap());
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            while let Some(message) = Message::read(&mut stdout).unwrap() {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let mut editor = Self { server, stdin, messages, directory: directory.to_path_buf() };
        let params = json!({
            "processId": null,
            "capabilities": {
                "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } }
            },
            "workspaceFolders": [{ "uri": uri(directory), "name": "project" }],
        });
        let result = editor.request("initialize", params).response_result.unwrap();
        assert_eq!(result["capabilities"]["textDocumentSync"]["change"], 1);
        assert_eq!(result["capabilities"]["positionEncoding"], "utf-16");
        editor.notify("initialized", json!({}));
        let Message::Request(registration) = editor.receive() else {
            panic!("expected a registration");
        };
        assert_eq!(registration.method, "client/registerCapability");
        editor
    }

    fn uri(&self, path: &str) -> String {
        uri(&self.directory.join(path))
    }

    fn send(&mut self, message: impl Into<Message>) {
        message.into().write(self.stdin.as_mut().unwrap()).unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification { method: method.to_owned(), params });
    }

    fn request(&mut self, method: &str, params: Value) -> Response {
        self.send(Request { id: 1.into(), method: method.to_owned(), params });
        match self.receive() {
            Message::Response(response) => response,
            message => panic!("expected a response, got {message:?}"),
        }
    }

    fn receive(&self) -> Message {
        self.messages.recv_timeout(TIMEOUT).unwrap()
    }

    fn receive_notification(&self, method: &str) -> Value {
        match self.receive() {
            Message::Notification(it) if it.method == method => it.params,
            message => panic!("expected {method}, got {message:?}"),
        }
    }

    fn receive_diagnostics(&self) -> PublishDiagnosticsParams {
        let params = self.receive_notification("textDocument/publishDiagnostics");
        serde_json::from_value(params).unwrap()
    }

    fn open_document(&mut self, path: &str, text: &str) {
        let document =
            json!({ "uri": self.uri(path), "languageId": "html", "version": 1, "text": text });
        self.notify("textDocument/didOpen", json!({ "textDocument": document }));
    }

    fn change_document(&mut self, path: &str, version: i32, text: &str) {
        let document = json!({ "uri": self.uri(path), "version": version });
        let params = json!({ "textDocument": document, "contentChanges": [{ "text": text }] });
        self.notify("textDocument/didChange", params);
    }

    /// What is published about a document when it opens.
    fn lint(&mut self, path: &str, text: &str) -> Vec<Diagnostic> {
        self.open_document(path, text);
        let published = self.receive_diagnostics();
        assert_eq!(published.uri.as_str(), self.uri(path));
        published.diagnostics
    }

    /// Writes the configuration, and tells the server as the editor does.
    fn configure(&mut self, json: &str) {
        fs::write(self.directory.join(CONFIG_FILE), json).unwrap();
        let change = json!({ "uri": self.uri(CONFIG_FILE), "type": 2 });
        self.notify("workspace/didChangeWatchedFiles", json!({ "changes": [change] }));
    }

    fn close(mut self) {
        self.request("shutdown", Value::Null).response_result.unwrap();
        self.notify("exit", Value::Null);
        assert_eq!(self.server.wait().unwrap().code(), Some(0));
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        // Already gone after a test that passed
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

fn rules(diagnostics: &[Diagnostic]) -> Vec<&str> {
    let codes = diagnostics.iter().map(|diagnostic| match &diagnostic.code {
        Some(NumberOrString::String(rule)) => rule.as_str(),
        code => panic!("expected a rule, got {code:?}"),
    });
    codes.collect()
}

#[test]
fn publishes_when_a_document_opens_changes_and_closes() {
    let directory = project("lifecycle", &[]);
    let mut editor = Editor::open(&directory, &[]);
    assert_eq!(editor.lint("a.html", "<p>{{ a === b }}</p>"), []);

    // Only the last of several quick changes is linted
    editor.change_document("a.html", 2, "<p>{{ a =");
    editor.change_document("a.html", 3, "<p>{{ a ==");
    editor.change_document("a.html", 4, "<p>{{ a == b }}</p>");
    let published = editor.receive_diagnostics();
    assert_eq!(published.version, Some(4));
    assert_eq!(rules(&published.diagnostics), ["eqeqeq"]);
    let diagnostic = serde_json::to_value(&published.diagnostics[0]).unwrap();
    assert_eq!(
        diagnostic,
        json!({
            "range": {
                "start": { "line": 0, "character": 6 },
                "end": { "line": 0, "character": 12 },
            },
            "severity": 1,
            "code": "eqeqeq",
            "source": "angular-template",
            "message": "Expected `===` but received `==`\nhelp: `==` and `!=` convert their operands before they compare them",
        })
    );

    let document = json!({ "textDocument": { "uri": editor.uri("a.html") } });
    editor.notify("textDocument/didSave", document.clone());
    assert_eq!(rules(&editor.receive_diagnostics().diagnostics), ["eqeqeq"]);

    editor.notify("textDocument/didClose", document);
    assert_eq!(editor.receive_diagnostics().diagnostics, []);
    editor.close();
}

#[test]
fn reports_what_the_command_line_does() {
    let examples = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples"));
    let examples = std::path::absolute(examples).unwrap();
    let mut editor = Editor::open(&examples, &[]);
    for name in ["counter.component.ts", "reading-list.html", "weather.html"] {
        let source = fs::read_to_string(examples.join(name)).unwrap();
        let diagnostics = editor.lint(name, &source);
        let reports = diagnostics.iter().map(|it| {
            let start = it.range.start;
            let rule = rules(std::slice::from_ref(it)).concat();
            let severity = if it.severity == Some(lsp_types::DiagnosticSeverity::ERROR) {
                "Error"
            } else {
                "Warning"
            };
            format!(
                "{name}:{}:{}: {} [{severity}/angular-template({rule})]",
                start.line + 1,
                start.character + 1,
                it.message.lines().next().unwrap()
            )
        });
        let output = Command::new(env!("CARGO_BIN_EXE_oxlint-angular-template"))
            .args(["--format", "unix", name])
            .current_dir(&examples)
            .output()
            .unwrap();
        let output = String::from_utf8(output.stdout).unwrap();
        let expected = output.lines().take_while(|line| !line.is_empty()).collect::<Vec<_>>();
        assert_eq!(reports.collect::<Vec<_>>(), expected);
    }
    editor.close();
}

#[test]
fn counts_utf_16_code_units() {
    let mut editor = Editor::open(&project("utf-16", &[]), &[]);
    let source = "@Component({ template: `\r\n<p>é😀 {{ a == '😀' }}` }) class A {}";
    let diagnostics = editor.lint("a.component.ts", source);
    assert_eq!(rules(&diagnostics), ["eqeqeq"]);
    let range = serde_json::to_value(diagnostics[0].range).unwrap();
    assert_eq!(
        range,
        json!({ "start": { "line": 1, "character": 10 }, "end": { "line": 1, "character": 19 } })
    );
    editor.close();
}

#[test]
fn survives_code_that_is_being_typed() {
    let mut editor = Editor::open(&project("typing", &[]), &[]);
    let template =
        "@for (a of b; track a.id) {<p [c]=\"{ d: a?.e | f:'g' }\">{{ a == `h${i}` }}</p>}";
    let component = "@Component({ template: `<p>{{ a == b }}</p>` }) class A { @Input() b = 1; }";
    for (path, source) in [("a.html", template), ("a.component.ts", component)] {
        for end in 0..source.len() {
            editor.lint(path, &source[..end]);
        }
        assert_eq!(rules(&editor.lint(path, source)), ["eqeqeq"]);
    }
    editor.close();
}

#[test]
fn follows_the_configuration() {
    let directory = project("configuration", &[(CONFIG_FILE, "{}")]);
    let mut editor = Editor::open(&directory, &[]);
    assert_eq!(rules(&editor.lint("a.html", FAULT)), ["eqeqeq"]);

    editor.configure(r#"{ "rules": { "eqeqeq": "off" } }"#);
    assert_eq!(editor.receive_diagnostics().diagnostics, []);

    editor.configure(r#"{ "rules": { "eqeqeq": "warn" } "#);
    assert_eq!(editor.receive_diagnostics().diagnostics, []);
    let message = editor.receive_notification("window/showMessage");
    let message = message["message"].as_str().unwrap();
    assert!(message.contains("the configuration is not valid JSON"), "{message}");

    // Shown once
    editor.configure("{");
    editor.receive_diagnostics();
    editor.receive_notification("window/showMessage");
    editor.configure("{");
    editor.receive_diagnostics();

    editor.configure(r#"{ "rules": { "eqeqeq": "warn" } }"#);
    let diagnostics = editor.receive_diagnostics().diagnostics;
    assert_eq!(diagnostics[0].severity, Some(lsp_types::DiagnosticSeverity::WARNING));
    editor.close();
}

#[test]
fn takes_the_closest_configuration_or_the_given_one() {
    let off = r#"{ "rules": { "eqeqeq": "off" }, "ignorePatterns": ["old"] }"#;
    let files = [("front/oxlint-angular-template.json", off), ("other.json", "{}")];
    let directory = project("closest", &files);
    let mut editor = Editor::open(&directory, &[]);
    assert_eq!(editor.lint("front/src/a.html", FAULT), []);
    assert_eq!(rules(&editor.lint("back/a.html", FAULT)), ["eqeqeq"]);
    editor.close();

    let mut editor = Editor::open(&directory, &["--config", "other.json"]);
    assert_eq!(rules(&editor.lint("front/src/a.html", FAULT)), ["eqeqeq"]);
    editor.close();
}

#[test]
fn leaves_out_what_the_command_line_does_not_list() {
    let files = [
        (CONFIG_FILE, r#"{ "ignorePatterns": ["old"] }"#),
        (".ignore", "dist\n"),
        ("old/a.html", FAULT),
        ("dist/a.html", FAULT),
        (".cache/a.html", FAULT),
        ("node_modules/a/a.html", FAULT),
        ("src/a.html", FAULT),
    ];
    let mut editor = Editor::open(&project("left-out", &files), &[]);
    for path in ["old/a.html", "dist/a.html", ".cache/a.html", "node_modules/a/a.html"] {
        assert_eq!(editor.lint(path, FAULT), [], "{path}");
    }
    for path in ["src/a.html", "src/not-saved-yet.html"] {
        assert_eq!(rules(&editor.lint(path, FAULT)), ["eqeqeq"], "{path}");
    }
    // Nothing is published about other files
    editor.open_document("a.css", "a {");
    assert_eq!(rules(&editor.lint("src/a.html", FAULT)), ["eqeqeq"]);
    editor.close();
}

#[test]
fn bounds_what_it_keeps() {
    let mut editor = Editor::open(&project("bounds", &[]), &[]);
    let large = " ".repeat(4 * 1024 * 1024 + 1);
    assert_eq!(editor.lint("large.html", &large), []);
    let message = editor.receive_notification("window/showMessage");
    assert!(message["message"].as_str().unwrap().ends_with("larger than 4194304 bytes"));

    assert_eq!(editor.lint("many.html", &FAULT.repeat(1001)).len(), 1000);

    for index in 2..128 {
        editor.lint(&format!("{index}.html"), "");
    }
    editor.open_document("one-too-many.html", FAULT);
    let message = editor.receive_notification("window/logMessage");
    assert!(message["message"].as_str().unwrap().contains("128 documents are open already"));

    // There is room again once one closes
    let document = json!({ "textDocument": { "uri": editor.uri("2.html") } });
    editor.notify("textDocument/didClose", document);
    editor.receive_diagnostics();
    editor.change_document("one-too-many.html", 2, FAULT);
    assert_eq!(rules(&editor.receive_diagnostics().diagnostics), ["eqeqeq"]);
    editor.close();
}

#[test]
fn answers_what_it_does_not_know() {
    let mut editor = Editor::open(&project("unknown", &[]), &[]);
    let error = editor.request("textDocument/hover", json!({})).response_result.unwrap_err();
    assert_eq!(error.code, -32601);
    editor.notify("textDocument/didOpen", json!({ "textDocument": 1 }));
    let message = editor.receive_notification("window/logMessage");
    assert!(message["message"].as_str().unwrap().starts_with("cannot read textDocument/didOpen"));
    editor.close();
}

#[test]
fn stops_when_the_editor_goes_away() {
    let mut editor = Editor::open(&project("gone", &[]), &[]);
    editor.stdin = None;
    assert_eq!(editor.server.wait().unwrap().code(), Some(2));
}
