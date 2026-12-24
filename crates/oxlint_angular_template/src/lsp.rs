//! The language server: publishes the diagnostics of the documents open in an editor.
//!
//! It lints each document as the command line would lint the file, but reads its text from the
//! editor. The configuration is read again every time, so that it is never out of date.

mod positions;
mod workspace;

use std::{
    collections::HashMap,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    DiagnosticSeverity, DidChangeTextDocumentParams, DidChangeWatchedFilesRegistrationOptions,
    DidChangeWorkspaceFoldersParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DidSaveTextDocumentParams, FileSystemWatcher, GlobPattern, InitializeParams, InitializeResult,
    LogMessageParams, MessageType, NumberOrString, OneOf, PositionEncodingKind,
    PublishDiagnosticsParams, Registration, RegistrationParams, ServerCapabilities, ServerInfo,
    ShowMessageParams, TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    TextDocumentSyncSaveOptions, Uri, WorkspaceFoldersServerCapabilities,
    WorkspaceServerCapabilities,
    notification::{
        DidChangeTextDocument, DidChangeWatchedFiles, DidChangeWorkspaceFolders,
        DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument, LogMessage,
        Notification as _, PublishDiagnostics, ShowMessage,
    },
    request::{RegisterCapability, Request as _},
};
use oxlint_angular_template_linter::{Diagnostic, Linter, Severity};
use oxlint_angular_template_syntax::limits::{SOURCE_BYTES_MAX, STACK_BYTES_MIN};

use crate::{
    arguments::Arguments,
    error::CliError,
    files::{self, FileKind},
    report::PLUGIN,
    run::{self, CONFIG_FILE},
};
use positions::Positions;

/// How long a document has to stay the same before it is linted.
const CHANGE_DELAY: Duration = Duration::from_millis(150);
/// How many documents are kept, at [`SOURCE_BYTES_MAX`] each at most.
const DOCUMENTS_MAX: usize = 128;
/// How many diagnostics a document may have. VS Code shows no more.
const DIAGNOSTICS_MAX: usize = 1000;

#[derive(Debug)]
struct Document {
    path: PathBuf,
    kind: FileKind,
    version: i32,
    /// `None` when it is larger than [`SOURCE_BYTES_MAX`].
    text: Option<String>,
    /// When to lint it, unless it was since it changed.
    due: Option<Instant>,
}

struct Server<'a> {
    connection: &'a Connection,
    arguments: &'a Arguments,
    folders: Vec<PathBuf>,
    documents: HashMap<Uri, Document>,
    /// What kept each document from being linted the last time.
    problems: HashMap<Uri, String>,
}

/// Serves an editor on stdin and stdout until it asks to stop.
pub(crate) fn serve(arguments: &Arguments) -> Result<(), CliError> {
    let (connection, io_threads) = Connection::stdio();
    thread::scope(|scope| {
        let builder = thread::Builder::new().stack_size(STACK_BYTES_MIN);
        let server = builder.spawn_scoped(scope, || run_server(&connection, arguments))?;
        server.join().map_err(|_| CliError::Worker)?
    })?;
    drop(connection);
    Ok(io_threads.join()?)
}

fn run_server(connection: &Connection, arguments: &Arguments) -> Result<(), CliError> {
    let (id, params) = connection.initialize_start()?;
    let params = serde_json::from_value::<InitializeParams>(params)?;
    let result = InitializeResult {
        capabilities: capabilities(),
        server_info: Some(ServerInfo {
            name: env!("CARGO_BIN_NAME").to_owned(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
    };
    connection.initialize_finish(id, serde_json::to_value(result)?)?;
    let workspace = params.capabilities.workspace.as_ref();
    let watched_files = workspace.and_then(|it| it.did_change_watched_files.as_ref());
    let can_watch = watched_files.and_then(|it| it.dynamic_registration).unwrap_or(false);
    let mut server = Server {
        connection,
        arguments,
        folders: workspace::folders(params),
        documents: HashMap::new(),
        problems: HashMap::new(),
    };
    if can_watch {
        server.watch_configurations()?;
    }
    server.run()
}

fn capabilities() -> ServerCapabilities {
    ServerCapabilities {
        position_encoding: Some(PositionEncodingKind::UTF16),
        text_document_sync: Some(TextDocumentSyncCapability::Options(TextDocumentSyncOptions {
            open_close: Some(true),
            change: Some(TextDocumentSyncKind::FULL),
            save: Some(TextDocumentSyncSaveOptions::Supported(true)),
            ..TextDocumentSyncOptions::default()
        })),
        workspace: Some(WorkspaceServerCapabilities {
            workspace_folders: Some(WorkspaceFoldersServerCapabilities {
                supported: Some(true),
                change_notifications: Some(OneOf::Left(true)),
            }),
            file_operations: None,
        }),
        ..ServerCapabilities::default()
    }
}

impl Server<'_> {
    /// Ends when the editor asks for it or goes away.
    fn run(&mut self) -> Result<(), CliError> {
        loop {
            let next = self.documents.iter().filter_map(|(uri, it)| Some((it.due?, uri)));
            let next = next.min_by_key(|(due, _)| *due).map(|(due, uri)| (due, uri.clone()));
            let message = match next {
                None => self.connection.receiver.recv().map_err(|_| CliError::Disconnected)?,
                Some((due, uri)) => match self.connection.receiver.recv_deadline(due) {
                    Ok(message) => message,
                    Err(error) if error.is_timeout() => {
                        self.lint(&uri)?;
                        continue;
                    }
                    Err(_) => return Err(CliError::Disconnected),
                },
            };
            match message {
                Message::Request(request) => {
                    if self.connection.handle_shutdown(&request)? {
                        return Ok(());
                    }
                    self.refuse(request)?;
                }
                Message::Notification(notification) => {
                    let method = notification.method.clone();
                    if let Err(error) = self.handle(notification) {
                        let message = format!("cannot read {method}: {error}");
                        self.log(MessageType::ERROR, message)?;
                    }
                }
                Message::Response(_) => {}
            }
        }
    }

    fn handle(&mut self, notification: Notification) -> Result<(), CliError> {
        let Notification { method, params } = notification;
        match method.as_str() {
            DidOpenTextDocument::METHOD => {
                let document =
                    serde_json::from_value::<DidOpenTextDocumentParams>(params)?.text_document;
                self.update(document.uri, document.version, document.text, Instant::now())
            }
            DidChangeTextDocument::METHOD => {
                let mut params = serde_json::from_value::<DidChangeTextDocumentParams>(params)?;
                let Some(change) = params.content_changes.pop() else { return Ok(()) };
                let document = params.text_document;
                let due = Instant::now() + CHANGE_DELAY;
                self.update(document.uri, document.version, change.text, due)
            }
            DidSaveTextDocument::METHOD => {
                let params = serde_json::from_value::<DidSaveTextDocumentParams>(params)?;
                if let Some(document) = self.documents.get_mut(&params.text_document.uri) {
                    document.due = Some(Instant::now());
                }
                Ok(())
            }
            DidCloseTextDocument::METHOD => {
                let params = serde_json::from_value::<DidCloseTextDocumentParams>(params)?;
                let uri = params.text_document.uri;
                self.problems.remove(&uri);
                match self.documents.remove(&uri) {
                    Some(_) => self.publish(uri, Vec::new(), None),
                    None => Ok(()),
                }
            }
            DidChangeWatchedFiles::METHOD => {
                self.lint_all_now();
                Ok(())
            }
            DidChangeWorkspaceFolders::METHOD => {
                let params = serde_json::from_value::<DidChangeWorkspaceFoldersParams>(params)?;
                let removed = params.event.removed.iter().filter_map(workspace::folder_path);
                let removed = removed.collect::<Vec<_>>();
                self.folders.retain(|folder| !removed.contains(folder));
                self.folders.extend(params.event.added.iter().filter_map(workspace::folder_path));
                self.lint_all_now();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Takes the text of a document that opened or changed, unless the command line does not lint
    /// such files.
    fn update(
        &mut self,
        uri: Uri,
        version: i32,
        text: String,
        due: Instant,
    ) -> Result<(), CliError> {
        let Some(path) = workspace::path(&uri) else { return Ok(()) };
        let Some(kind) = files::kind(&path) else { return Ok(()) };
        if !self.documents.contains_key(&uri) && self.documents.len() >= DOCUMENTS_MAX {
            let message = format!(
                "{} is not linted: {DOCUMENTS_MAX} documents are open already",
                path.display()
            );
            return self.log(MessageType::WARNING, message);
        }
        let text = (text.len() <= SOURCE_BYTES_MAX).then_some(text);
        self.documents.insert(uri, Document { path, kind, version, text, due: Some(due) });
        Ok(())
    }

    fn lint_all_now(&mut self) {
        let now = Instant::now();
        for document in self.documents.values_mut() {
            document.due = Some(now);
        }
    }

    /// Publishes the diagnostics of a document, or shows why there are none.
    fn lint(&mut self, uri: &Uri) -> Result<(), CliError> {
        let Some(document) = self.documents.get_mut(uri) else { return Ok(()) };
        document.due = None;
        let version = document.version;
        let (diagnostics, problem) = match diagnostics(document, &self.folders, self.arguments) {
            Ok(diagnostics) => (diagnostics, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };
        self.publish(uri.clone(), diagnostics, Some(version))?;
        let Some(problem) = problem else {
            self.problems.remove(uri);
            return Ok(());
        };
        // Once, however many documents have the same configuration
        let is_known = self.problems.values().any(|known| *known == problem);
        self.problems.insert(uri.clone(), problem.clone());
        if is_known {
            return Ok(());
        }
        self.notify::<ShowMessage>(ShowMessageParams { typ: MessageType::ERROR, message: problem })
    }

    fn publish(
        &self,
        uri: Uri,
        diagnostics: Vec<lsp_types::Diagnostic>,
        version: Option<i32>,
    ) -> Result<(), CliError> {
        self.notify::<PublishDiagnostics>(PublishDiagnosticsParams { uri, diagnostics, version })
    }

    fn log(&self, typ: MessageType, message: String) -> Result<(), CliError> {
        self.notify::<LogMessage>(LogMessageParams { typ, message })
    }

    fn notify<N: lsp_types::notification::Notification>(
        &self,
        params: N::Params,
    ) -> Result<(), CliError> {
        self.send(Notification {
            method: N::METHOD.to_owned(),
            params: serde_json::to_value(params)?,
        })
    }

    fn send(&self, message: impl Into<Message>) -> Result<(), CliError> {
        self.connection.sender.send(message.into()).map_err(|_| CliError::Disconnected)
    }

    fn refuse(&self, request: Request) -> Result<(), CliError> {
        let message = format!("{} is not supported", request.method);
        self.send(Response::new_err(request.id, ErrorCode::MethodNotFound as i32, message))
    }

    /// Asks the editor to tell when a configuration changes.
    fn watch_configurations(&self) -> Result<(), CliError> {
        let config = self.arguments.config.as_deref().and_then(Path::file_name);
        let name = config.map_or(CONFIG_FILE.into(), |name| name.to_string_lossy());
        let watcher = FileSystemWatcher {
            glob_pattern: GlobPattern::String(format!("**/{name}")),
            kind: None,
        };
        let options = DidChangeWatchedFilesRegistrationOptions { watchers: vec![watcher] };
        let registration = Registration {
            id: "configurations".to_owned(),
            method: DidChangeWatchedFiles::METHOD.to_owned(),
            register_options: Some(serde_json::to_value(options)?),
        };
        let params = RegistrationParams { registrations: vec![registration] };
        self.send(Request {
            id: 0.into(),
            method: RegisterCapability::METHOD.to_owned(),
            params: serde_json::to_value(params)?,
        })
    }
}

/// What the command line would report on the file of a document, if it had its text.
fn diagnostics(
    document: &Document,
    folders: &[PathBuf],
    arguments: &Arguments,
) -> Result<Vec<lsp_types::Diagnostic>, CliError> {
    let Document { path, kind, .. } = document;
    let directory = workspace::directory(path, folders, arguments.config.is_some());
    let linter = Linter::new(run::config(arguments, directory)?);
    // A new document has no file yet
    if linter.is_ignored(path) || path.exists() && !files::is_listed(directory, path) {
        return Ok(Vec::new());
    }
    let Some(text) = &document.text else {
        return Err(CliError::FileTooLarge { path: path.clone(), bytes_max: SOURCE_BYTES_MAX });
    };
    // The editor would have to start the server again, and would give up after a few times
    let lint = AssertUnwindSafe(|| run::lint_source(&linter, path, *kind, text));
    let mut diagnostics = panic::catch_unwind(lint).map_err(|_| CliError::Rule(path.clone()))?;
    diagnostics.truncate(DIAGNOSTICS_MAX);
    let positions = Positions::new(text, &diagnostics);
    Ok(diagnostics.iter().map(|diagnostic| to_protocol(diagnostic, &positions)).collect())
}

fn to_protocol(diagnostic: &Diagnostic, positions: &Positions) -> lsp_types::Diagnostic {
    let severity = match diagnostic.severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warning => DiagnosticSeverity::WARNING,
    };
    let message = match diagnostic.help {
        Some(help) => format!("{}\nhelp: {help}", diagnostic.message),
        None => diagnostic.message.clone(),
    };
    lsp_types::Diagnostic {
        range: positions.range(diagnostic),
        severity: Some(severity),
        code: Some(NumberOrString::String(diagnostic.rule.to_owned())),
        source: Some(PLUGIN.to_owned()),
        message,
        ..lsp_types::Diagnostic::default()
    }
}
