use lsp_types::notification::{
    DidChangeTextDocument, DidOpenTextDocument, Exit, Initialized, Notification, PublishDiagnostics,
};
use lsp_types::request::{Initialize, Request, Shutdown};
use lsp_types::{
    Diagnostic, DidChangeTextDocumentParams, DidOpenTextDocumentParams, InitializeParams,
    InitializeResult, InitializedParams, Position, PublishDiagnosticsParams, ServerCapabilities,
    TextDocumentContentChangeEvent, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, Uri, VersionedTextDocumentIdentifier,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::str::FromStr;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// A client of the language server, which runs `packet lsp`.
///
/// The client opens & edits the schema files of the `project/` folder.
///
/// # Note
/// - A file is named by its path in the `project/` folder. (ex: `extra/lone.pps`)
/// - A function panics when the server doesn't answer as the protocol says, since it is for tests.
#[derive(Debug)]
pub struct LspClient {
    process: Child,
    input: ChildStdin,
    messages: Receiver<Value>,
    next_id: i64,
    texts: HashMap<String, (String, i32)>,
    capabilities: ServerCapabilities,
}

impl LspClient {
    //! Constants

    /// The longest the client waits for a message of the server.
    const TIMEOUT: Duration = Duration::from_secs(30);
}

impl LspClient {
    //! Construction

    /// Starts the language server & initializes it.
    ///
    /// # Panics
    /// Panics if the server can't be started, or doesn't initialize.
    #[must_use]
    pub fn start() -> Self {
        let binary: PathBuf =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../compile/target/debug/packet");
        let mut process: Child = Command::new(&binary)
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("could not run {}: {error}", binary.display()));
        let input: ChildStdin = process.stdin.take().expect("the input of the server");
        let output = process.stdout.take().expect("the output of the server");
        let (sender, messages): (Sender<Value>, Receiver<Value>) = channel();
        std::thread::spawn(move || read_messages(BufReader::new(output), &sender));
        let mut client: Self = Self {
            process,
            input,
            messages,
            next_id: 0,
            texts: HashMap::default(),
            capabilities: ServerCapabilities::default(),
        };
        let initialized: InitializeResult =
            client.request::<Initialize>(InitializeParams::default());
        client.capabilities = initialized.capabilities;
        client.notify::<Initialized>(InitializedParams {});
        client
    }
}

impl LspClient {
    //! Properties

    /// Gets the capabilities of the server.
    #[must_use]
    pub const fn capabilities(&self) -> &ServerCapabilities {
        &self.capabilities
    }
}

impl LspClient {
    //! Files

    /// Gets the URI of the `file`.
    ///
    /// # Panics
    /// Panics if the path of the `file` isn't a URI.
    #[must_use]
    pub fn uri(&self, file: &str) -> Uri {
        let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("project")
            .join(file);
        Uri::from_str(format!("file://{}", path.display()).as_str()).expect("a file URI")
    }

    /// Gets the text of the `file` in the editor, or of its file when it isn't open.
    ///
    /// # Panics
    /// Panics if the `file` can't be read.
    #[must_use]
    pub fn text(&self, file: &str) -> String {
        match self.texts.get(file) {
            Some((text, _)) => text.clone(),
            None => {
                let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("project")
                    .join(file);
                std::fs::read_to_string(path).expect("a schema file of the project")
            }
        }
    }

    /// Opens the `file` with the text of its file.
    pub fn open(&mut self, file: &str) {
        let text: String = self.text(file);
        self.open_with(file, text.as_str());
    }

    /// Opens the `file` with the `text`.
    pub fn open_with(&mut self, file: &str, text: &str) {
        self.texts.insert(file.to_string(), (text.to_string(), 1));
        let document: TextDocumentItem =
            TextDocumentItem::new(self.uri(file), "pps".to_string(), 1, text.to_string());
        self.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: document,
        });
    }

    /// Changes the text of the open `file` to the `text`.
    ///
    /// # Panics
    /// Panics if the `file` isn't open.
    pub fn change(&mut self, file: &str, text: &str) {
        let (_, version): (String, i32) = self.texts.remove(file).expect("an open file");
        self.texts
            .insert(file.to_string(), (text.to_string(), version + 1));
        self.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier::new(self.uri(file), version + 1),
            content_changes: vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: text.to_string(),
            }],
        });
    }

    /// Gets the position in the `file` of the start of the `needle`, plus the `ahead` chars.
    #[must_use]
    pub fn at(&self, file: &str, needle: &str, ahead: u32) -> TextDocumentPositionParams {
        let position: Position = crate::position_of(self.text(file).as_str(), needle, ahead);
        TextDocumentPositionParams::new(TextDocumentIdentifier::new(self.uri(file)), position)
    }
}

impl LspClient {
    //! Messages

    /// Sends the request `R` with the `params`. Returns its result.
    ///
    /// # Panics
    /// Panics if the server answers with an error.
    pub fn request<R>(&mut self, params: R::Params) -> R::Result
    where
        R: Request,
    {
        let response: Value = self.send_request::<R>(params);
        if let Some(error) = response.get("error") {
            panic!("{} failed: {error}", R::METHOD);
        }
        let result: Value = response.get("result").cloned().unwrap_or(Value::Null);
        serde_json::from_value(result).expect("a result of the request")
    }

    /// Sends the request `R` with the `params`. Returns the message of its error.
    ///
    /// # Panics
    /// Panics if the server answers without an error.
    pub fn request_error<R>(&mut self, params: R::Params) -> String
    where
        R: Request,
    {
        let response: Value = self.send_request::<R>(params);
        let message: Option<&str> = response
            .get("error")
            .and_then(|error: &Value| error.get("message"))
            .and_then(Value::as_str);
        message
            .unwrap_or_else(|| panic!("expected {} to fail: {response}", R::METHOD))
            .to_string()
    }

    /// Sends the notification `N` with the `params`.
    pub fn notify<N>(&mut self, params: N::Params)
    where
        N: Notification,
    {
        self.send(json!({ "jsonrpc": "2.0", "method": N::METHOD, "params": params }));
    }

    /// Waits for the diagnostics of the current text of the open `file`.
    ///
    /// # Panics
    /// Panics if the `file` isn't open, or if the server doesn't publish them.
    pub fn diagnostics(&mut self, file: &str) -> Vec<Diagnostic> {
        let (uri, version): (Uri, i32) = (self.uri(file), self.texts[file].1);
        loop {
            let message: Value = self.receive();
            if message.get("method").and_then(Value::as_str) != Some(PublishDiagnostics::METHOD) {
                continue;
            }
            let params: PublishDiagnosticsParams =
                serde_json::from_value(message["params"].clone()).expect("diagnostics");
            if params.uri == uri && params.version == Some(version) {
                return params.diagnostics;
            }
        }
    }

    /// Sends the request `R` with the `params`. Returns its response.
    fn send_request<R>(&mut self, params: R::Params) -> Value
    where
        R: Request,
    {
        self.next_id += 1;
        let id: i64 = self.next_id;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": R::METHOD, "params": params }));
        loop {
            let message: Value = self.receive();
            if message.get("id").and_then(Value::as_i64) == Some(id) {
                return message;
            }
        }
    }

    /// Sends the `message`.
    fn send(&mut self, message: Value) {
        let body: String = message.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len())
            .and_then(|()| self.input.flush())
            .expect("a message to the server");
    }

    /// Receives the next message of the server.
    fn receive(&self) -> Value {
        self.messages
            .recv_timeout(Self::TIMEOUT)
            .expect("a message of the server")
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.request::<Shutdown>(());
            self.notify::<Exit>(());
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Reads each message of the server from the `output` & sends it to the `sender`.
///
/// The messages are read until the output ends.
fn read_messages<R>(mut output: BufReader<R>, sender: &Sender<Value>)
where
    R: Read,
{
    loop {
        let mut len: usize = 0;
        loop {
            let mut line: String = String::default();
            if output.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line: &str = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                len = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body: Vec<u8> = vec![0; len];
        if output.read_exact(&mut body).is_err() {
            return;
        }
        let Ok(message) = serde_json::from_slice::<Value>(&body) else {
            return;
        };
        if sender.send(message).is_err() {
            return;
        }
    }
}
