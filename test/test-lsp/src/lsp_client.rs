use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Exit, Initialized,
    Notification, PublishDiagnostics,
};
use lsp_types::request::{Initialize, Request, Shutdown};
use lsp_types::{
    ClientCapabilities, Diagnostic, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentChanges, InitializeParams, InitializeResult,
    InitializedParams, OneOf, Position, PublishDiagnosticsParams, ServerCapabilities,
    TextDocumentContentChangeEvent, TextDocumentEdit, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, TextEdit, Uri, VersionedTextDocumentIdentifier, WorkspaceEdit,
    WorkspaceFolder,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::str::FromStr;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A client of the language server, which runs `packet lsp`.
///
/// The client opens and edits the schema files of the `project/` folder, or of a copy of it.
///
/// # Note
/// - A file is named by its path in the project folder. (ex: `extra/lone.pps`)
/// - A function panics when the server doesn't answer as the protocol says, since it is for tests.
/// - A message that isn't the one a function waits for is kept, so no diagnostics are lost.
/// - A client that is dropped ends the session, and panics if the server doesn't end with it.
#[derive(Debug)]
pub struct LspClient {
    root: PathBuf,
    process: Child,
    input: ChildStdin,
    messages: Receiver<Value>,
    kept: VecDeque<Value>,
    errors: Arc<Mutex<String>>,
    next_id: i64,
    texts: HashMap<String, (String, i32)>,
    capabilities: ServerCapabilities,
}

impl LspClient {
    //! Constants

    /// The longest the client waits for a message of the server, or for the server to end.
    const TIMEOUT: Duration = Duration::from_secs(30);

    /// The method of the request the client syncs with, which no server has.
    const SYNC_METHOD: &'static str = "$/test/sync";
}

impl LspClient {
    //! Construction

    /// Starts the language server for the `project/` folder and initializes it.
    ///
    /// # Panics
    /// Panics if the server can't be started, or doesn't initialize.
    #[must_use]
    pub fn start() -> Self {
        Self::start_with(Self::project(), ClientCapabilities::default())
    }

    /// Starts the language server for the project in the `root` folder and initializes it.
    ///
    /// The client has the `capabilities`.
    ///
    /// # Panics
    /// Panics if the server can't be started, or doesn't initialize.
    #[must_use]
    pub fn start_with(root: PathBuf, capabilities: ClientCapabilities) -> Self {
        Self::start_with_folders(root, capabilities, None)
    }

    /// Starts the language server with explicit `workspace_folders` in `InitializeParams`.
    ///
    /// # Panics
    /// Panics if the server can't be started, or doesn't initialize.
    #[must_use]
    pub fn start_with_folders(
        root: PathBuf,
        capabilities: ClientCapabilities,
        workspace_folders: Option<Vec<WorkspaceFolder>>,
    ) -> Self {
        let mut process: Child = Self::spawn(root.as_path());
        let input: ChildStdin = process.stdin.take().expect("the input of the server");
        let output = process.stdout.take().expect("the output of the server");
        let (sender, messages): (Sender<Value>, Receiver<Value>) = channel();
        std::thread::spawn(move || read_messages(BufReader::new(output), &sender));
        let errors: Arc<Mutex<String>> = Arc::default();
        let error_output = process.stderr.take().expect("the errors of the server");
        let written: Arc<Mutex<String>> = Arc::clone(&errors);
        std::thread::spawn(move || read_errors(BufReader::new(error_output), &written));
        let mut client: Self = Self {
            root,
            process,
            input,
            messages,
            kept: VecDeque::default(),
            errors,
            next_id: 0,
            texts: HashMap::default(),
            capabilities: ServerCapabilities::default(),
        };
        let initialized: InitializeResult = client.request::<Initialize>(InitializeParams {
            capabilities,
            workspace_folders,
            ..InitializeParams::default()
        });
        client.capabilities = initialized.capabilities;
        client.notify::<Initialized>(InitializedParams {});
        client
    }

    /// Gets the path to the `packet` compiler binary.
    #[must_use]
    pub fn packet_binary() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../compile/target/debug")
            .join(format!("packet{}", std::env::consts::EXE_SUFFIX))
    }

    /// Gets the folder that the server of the `root` folder reads the fetched dependencies from.
    ///
    /// # Note
    /// - It is named after the `root`, since the tests run at the same time.
    ///
    /// # Panics
    /// Panics if the `root` has no name.
    #[must_use]
    pub fn packet_home(root: &Path) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/packet-home")
            .join(root.file_name().expect("the name of the root"))
    }

    /// Gets the `project/` folder.
    #[must_use]
    pub fn project() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("project")
    }

    /// Copies the `project/` folder to the `root` folder, in place of what it had.
    ///
    /// # Panics
    /// Panics if the project can't be copied.
    pub fn copy_project(root: &Path) {
        if root.exists() {
            std::fs::remove_dir_all(root).expect("the old copy of the project removed");
        }
        copy_folder(Self::project().as_path(), root);
    }

    /// Runs `packet lsp` for the `root` folder, with the compiler that `test/build.sh` builds.
    fn spawn(root: &Path) -> Child {
        let binary: PathBuf = Self::packet_binary();
        assert!(
            binary.is_file(),
            "no compiler at {}, which `test/build.sh` builds",
            binary.display()
        );
        Command::new(&binary)
            .arg("lsp")
            .env("PACKET_HOME", Self::packet_home(root))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("could not run {}: {error}", binary.display()))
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
    /// # Note
    /// - A byte of the path that a URI can't have is percent-encoded, like the server does.
    /// - A path of Windows starts with its drive. (ex: `file:///C:/`)
    ///
    /// # Panics
    /// Panics if the path of the `file` isn't a URI.
    #[must_use]
    pub fn uri(&self, file: &str) -> Uri {
        let path: PathBuf = self.root.join(file);
        let mut uri: String = String::from(if cfg!(windows) { "file:///" } else { "file://" });
        for byte in path.to_str().expect("a UTF-8 path").bytes() {
            if cfg!(windows) && byte == b'\\' {
                uri.push('/');
            } else if byte.is_ascii_alphanumeric()
                || b"/-._~".contains(&byte)
                || (cfg!(windows) && byte == b':')
            {
                uri.push(byte as char);
            } else {
                write!(uri, "%{byte:02X}").expect("a string");
            }
        }
        Uri::from_str(uri.as_str()).expect("a file URI")
    }

    /// Gets the file at the `uri`.
    ///
    /// # Panics
    /// Panics if the `uri` isn't of a file of the `project/` folder.
    #[must_use]
    pub fn file_of(&self, uri: &Uri) -> String {
        let root: Uri = self.uri("");
        let root: &str = root.as_str().trim_end_matches('/');
        uri.as_str()
            .strip_prefix(root)
            .and_then(|file: &str| file.strip_prefix('/'))
            .unwrap_or_else(|| panic!("expected a file of the project: {}", uri.as_str()))
            .to_string()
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
                std::fs::read_to_string(self.root.join(file)).expect("a schema file of the project")
            }
        }
    }

    /// Writes the `text` to the `file` on disk.
    ///
    /// # Panics
    /// Panics if the project is the `project/` folder, which a test never writes, or if the file
    /// can't be written.
    pub fn write(&self, file: &str, text: &str) {
        assert_ne!(
            self.root,
            Self::project(),
            "a test never writes the project"
        );
        std::fs::write(self.root.join(file), text).expect("a schema file written");
    }

    /// Opens the `file` with the text of its file.
    pub fn open(&mut self, file: &str) {
        let text: String = self.text(file);
        self.open_with(file, text.as_str());
    }

    /// Opens the `file` with the `text`.
    ///
    /// # Panics
    /// Panics if the `file` is open, since the protocol opens a file once.
    pub fn open_with(&mut self, file: &str, text: &str) {
        assert!(!self.texts.contains_key(file), "{file} is open");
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

    /// Closes the open `file`, so its text is the text of its file again.
    ///
    /// # Panics
    /// Panics if the `file` isn't open.
    pub fn close(&mut self, file: &str) {
        self.texts.remove(file).expect("an open file");
        self.notify::<DidCloseTextDocument>(DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier::new(self.uri(file)),
        });
    }

    /// Gets the text of each file that the `edit` changes, by its file.
    ///
    /// # Panics
    /// Panics if the `edit` isn't a list of document edits.
    #[must_use]
    pub fn edited(&self, edit: &WorkspaceEdit) -> BTreeMap<String, String> {
        let Some(DocumentChanges::Edits(changes)) = &edit.document_changes else {
            panic!("expected document edits: {edit:?}");
        };
        let mut texts: BTreeMap<String, String> = BTreeMap::default();
        for change in changes {
            let file: String = self.file_of(&change.text_document.uri);
            let version: Option<i32> = self.texts.get(&file).map(|(_, version)| *version);
            assert_eq!(
                change.text_document.version, version,
                "the version of {file}"
            );
            let text: String = crate::apply_edits(self.text(&file).as_str(), &text_edits(change));
            assert!(texts.insert(file.clone(), text).is_none(), "{file} twice");
        }
        texts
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
        let response: Value = self.call(R::METHOD, json!(params));
        if let Some(error) = response.get("error") {
            panic!("{} failed: {error}", R::METHOD);
        }
        let result: Value = response.get("result").cloned().unwrap_or(Value::Null);
        serde_json::from_value(result).expect("a result of the request")
    }

    /// Sends the request `R` with the `params`. Returns the code and the message of its error.
    ///
    /// # Panics
    /// Panics if the server answers without an error.
    pub fn request_error<R>(&mut self, params: R::Params) -> (i64, String)
    where
        R: Request,
    {
        let response: Value = self.call(R::METHOD, json!(params));
        let error: Option<(i64, &str)> = response.get("error").and_then(|error: &Value| {
            Some((
                error.get("code")?.as_i64()?,
                error.get("message")?.as_str()?,
            ))
        });
        let (code, message): (i64, &str) =
            error.unwrap_or_else(|| panic!("expected {} to fail: {response}", R::METHOD));
        (code, message.to_string())
    }

    /// Sends a raw JSON-RPC request and returns its response.
    pub fn raw_request(&mut self, method: &str, params: Value) -> Value {
        self.call(method, params)
    }

    /// Sends a raw JSON-RPC notification.
    pub fn raw_notify(&mut self, method: &str, params: Value) {
        self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }))
            .expect("a message to the server");
    }

    /// Sends the notification `N` with the `params`.
    pub fn notify<N>(&mut self, params: N::Params)
    where
        N: Notification,
    {
        self.send(&json!({ "jsonrpc": "2.0", "method": N::METHOD, "params": params }))
            .expect("a message to the server");
    }

    /// Waits for the request of the server with the `method`, and answers it with no result.
    ///
    /// Returns its params.
    ///
    /// # Panics
    /// Panics if the server doesn't send it.
    pub fn server_request(&mut self, method: &str) -> Value {
        let is_wanted = |message: &Value| {
            message.get("id").is_some()
                && message.get("method").and_then(Value::as_str) == Some(method)
        };
        let request: Value = match self.kept.iter().position(is_wanted) {
            Some(index) => self.kept.remove(index).expect("a kept request"),
            None => self.wait_for(is_wanted),
        };
        let id: Value = request.get("id").cloned().unwrap_or(Value::Null);
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "result": Value::Null }))
            .expect("a message to the server");
        request.get("params").cloned().unwrap_or(Value::Null)
    }

    /// Gets the method of each request of the server that no test waited for.
    ///
    /// # Note
    /// - They are the ones it sent before it handled each message it was sent.
    pub fn server_requests(&mut self) -> Vec<String> {
        let response: Value = self.call(Self::SYNC_METHOD, Value::Null);
        assert!(response.get("error").is_some(), "a sync: {response}");
        self.kept
            .iter()
            .filter(|message: &&Value| message.get("id").is_some())
            .filter_map(|message: &Value| Some(message.get("method")?.as_str()?.to_string()))
            .collect()
    }

    /// Sends the request of the `method` with the `params`. Returns its response.
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id: i64 = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .expect("a message to the server");
        self.wait_for(|message: &Value| message.get("id").and_then(Value::as_i64) == Some(id))
    }

    /// Sends the `message`.
    fn send(&mut self, message: &Value) -> std::io::Result<()> {
        let body: String = message.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.input.flush()
    }

    /// Waits for the message of the server that `is_wanted`, and keeps the ones before it.
    ///
    /// # Panics
    /// Panics if the server doesn't send it, with what the server wrote to its standard error.
    fn wait_for<F>(&mut self, is_wanted: F) -> Value
    where
        F: Fn(&Value) -> bool,
    {
        loop {
            match self.messages.recv_timeout(Self::TIMEOUT) {
                Ok(message) if is_wanted(&message) => return message,
                Ok(message) => self.kept.push_back(message),
                Err(error) => panic!("no message of the server, {error}: {}", self.state()),
            }
        }
    }

    /// Gets the state of the server: whether it runs, and what it wrote to its standard error.
    fn state(&mut self) -> String {
        let errors: String = self
            .errors
            .lock()
            .map_or_else(|_| String::default(), |errors| errors.clone());
        match self.process.try_wait() {
            Ok(Some(status)) => format!("the server ended with {status}\n{errors}"),
            _ => format!("the server runs\n{errors}"),
        }
    }
}

impl LspClient {
    //! Diagnostics

    /// Gets the diagnostics of the current text of the open `file`.
    ///
    /// # Note
    /// - They are the last ones of the `file`, once the server handled each message it was sent.
    ///
    /// # Panics
    /// Panics if the `file` isn't open, or if the server doesn't publish them.
    pub fn diagnostics(&mut self, file: &str) -> Vec<Diagnostic> {
        let version: i32 = self.texts.get(file).expect("an open file").1;
        let published: PublishDiagnosticsParams = match self.published(file) {
            Some(published) => published,
            None => {
                let uri: Uri = self.uri(file);
                let message: Value =
                    self.wait_for(|message: &Value| diagnostics_of(message, &uri).is_some());
                diagnostics_of(&message, &uri).expect("diagnostics")
            }
        };
        assert_eq!(published.version, Some(version), "the version of {file}");
        published.diagnostics
    }

    /// Waits for the server to publish the diagnostics of the open `file` on its own.
    ///
    /// # Note
    /// - The client sends no request, so the server publishes them once the client is idle.
    ///
    /// # Panics
    /// Panics if the `file` isn't open, or if the server doesn't publish them.
    pub fn idle_diagnostics(&mut self, file: &str) -> PublishDiagnosticsParams {
        assert!(self.texts.contains_key(file), "{file} isn't open");
        let uri: Uri = self.uri(file);
        let message: Value =
            self.wait_for(|message: &Value| diagnostics_of(message, &uri).is_some());
        diagnostics_of(&message, &uri).expect("diagnostics")
    }

    /// Waits for the server to publish diagnostics of the `file` without sending it a message.
    ///
    /// # Panics
    /// Panics if the server doesn't publish diagnostics for the `file` within the timeout.
    pub fn wait_published(&mut self, file: &str) -> PublishDiagnosticsParams {
        let uri: Uri = self.uri(file);
        let message: Value =
            self.wait_for(|message: &Value| diagnostics_of(message, &uri).is_some());
        diagnostics_of(&message, &uri).expect("diagnostics")
    }

    /// Gets the diagnostics of the `file` that the server published last.
    ///
    /// There are none if the server published none since they were last read.
    ///
    /// # Note
    /// - The server handled each message it was sent first, so they are of the current texts.
    /// - A file that isn't open has diagnostics too, without a version.
    ///
    /// # Panics
    /// Panics if the server answers the request the client syncs with.
    pub fn published(&mut self, file: &str) -> Option<PublishDiagnosticsParams> {
        let response: Value = self.call(Self::SYNC_METHOD, Value::Null);
        assert!(response.get("error").is_some(), "a sync: {response}");
        let uri: Uri = self.uri(file);
        let mut published: Option<PublishDiagnosticsParams> = None;
        self.kept.retain(|message: &Value| {
            let found: Option<PublishDiagnosticsParams> = diagnostics_of(message, &uri);
            let is_kept: bool = found.is_none();
            published = found.or(published.take());
            is_kept
        });
        published
    }
}

impl LspClient {
    //! End

    /// Ends the session as the protocol says: a shutdown, an exit, and a server that ends well.
    ///
    /// # Errors
    /// Returns what the server did instead.
    fn end(&mut self) -> Result<(), String> {
        self.next_id += 1;
        let id: i64 = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": Shutdown::METHOD }))
            .map_err(|error| format!("no shutdown was sent: {error}"))?;
        loop {
            let message: Value = self
                .messages
                .recv_timeout(Self::TIMEOUT)
                .map_err(|error| format!("no answer to the shutdown, {error}"))?;
            if message.get("id").and_then(Value::as_i64) == Some(id) {
                break;
            }
        }
        self.send(&json!({ "jsonrpc": "2.0", "method": Exit::METHOD }))
            .map_err(|error| format!("no exit was sent: {error}"))?;
        match self.ended() {
            Some(status) if status.success() => Ok(()),
            Some(status) => Err(format!("the server ended with {status}")),
            None => Err("the server runs after the exit".to_string()),
        }
    }

    /// Waits for the server to end. Gets its exit status, if it ended in time.
    fn ended(&mut self) -> Option<ExitStatus> {
        let start: Instant = Instant::now();
        loop {
            match self.process.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if start.elapsed() < Self::TIMEOUT => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                _ => return None,
            }
        }
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        let ended: Result<(), String> = if std::thread::panicking() {
            Ok(())
        } else {
            self.end()
        };
        let _ = self.process.kill();
        let _ = self.process.wait();
        if let Err(error) = ended {
            panic!("{error}: {}", self.state());
        }
    }
}

/// Gets the diagnostics of the file at the `uri` that the `message` publishes, if it does.
fn diagnostics_of(message: &Value, uri: &Uri) -> Option<PublishDiagnosticsParams> {
    if message.get("method").and_then(Value::as_str) != Some(PublishDiagnostics::METHOD) {
        return None;
    }
    let params: PublishDiagnosticsParams =
        serde_json::from_value(message.get("params")?.clone()).expect("diagnostics");
    (params.uri == *uri).then_some(params)
}

/// Copies the files of the `from` folder to the `to` folder, and those of its folders.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder of the copy");
    for entry in std::fs::read_dir(from).expect("a folder of the project") {
        let path: PathBuf = entry.expect("a file of the project").path();
        let copy: PathBuf = to.join(path.file_name().expect("a file name"));
        if path.is_dir() {
            copy_folder(path.as_path(), copy.as_path());
        } else {
            std::fs::copy(path.as_path(), copy.as_path()).expect("a copied file");
        }
    }
}

/// Gets the text edits of the `change` of a document.
fn text_edits(change: &TextDocumentEdit) -> Vec<TextEdit> {
    change
        .edits
        .iter()
        .map(|edit: &OneOf<TextEdit, _>| match edit {
            OneOf::Left(edit) => edit.clone(),
            OneOf::Right(edit) => edit.text_edit.clone(),
        })
        .collect()
}

/// Reads what the server writes to its standard error from the `output` into `written`.
fn read_errors<R>(output: BufReader<R>, written: &Arc<Mutex<String>>)
where
    R: Read,
{
    for line in output.lines().map_while(Result::ok) {
        if let Ok(mut written) = written.lock() {
            written.push_str(line.as_str());
            written.push('\n');
        }
    }
}

/// Reads each message of the server from the `output` and sends it to the `sender`.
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
