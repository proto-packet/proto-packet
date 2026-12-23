use crate::language_server::{FileDiagnostics, LanguageServer, OpenFile};
use crate::{
    LspError, ProjectChecker, ProjectIndex, RootFinder, SchemaFileChecker, WarningFinder, path_uri,
    uri_key, uri_path,
};
use lsp_server::{Message, Notification};
use lsp_types::notification::{Notification as NotificationType, PublishDiagnostics};
use lsp_types::{Diagnostic, PublishDiagnosticsParams, Uri};
use proto_packet_compile::{CompileError, FileWarnings};
use proto_packet_gen::GenError;
use proto_packet_link::LinkWarning;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The diagnostics of each file, by its URI.
type Diagnostics = HashMap<String, FileDiagnostics>;

/// The warnings of each schema file, by its path.
type Warnings = HashMap<PathBuf, Vec<LinkWarning>>;

/// The open schema files without errors, by the project each is checked in.
#[derive(Debug, Default)]
struct Projects {
    /// The paths of the open files of each root folder.
    roots: BTreeMap<PathBuf, BTreeSet<PathBuf>>,

    /// The paths of the open files without a root, which are checked alone.
    alone: Vec<PathBuf>,
}

impl LanguageServer {
    //! Check

    /// Checks the open files and their projects, and publishes their diagnostics.
    ///
    /// # Note
    /// - A file with errors alone has only those, and its project isn't checked.
    /// - The open files with the same root folder are checked as one project. (see [RootFinder])
    /// - A file without a root is checked alone.
    /// - A project stops at its first error, which can be in a file that isn't open.
    /// - A file checked alone has no reserved mod name, since its mod path isn't known.
    pub(super) fn check(&mut self) -> Result<(), LspError> {
        let (mut diagnostics, projects): (Diagnostics, Projects) = self.check_files();
        let (warnings, pending): (Warnings, BTreeSet<PathBuf>) =
            self.check_projects(&projects, &mut diagnostics);
        self.add_warnings(&mut diagnostics, &warnings);
        self.warnings = warnings;
        self.pending_dependencies = pending;
        self.is_stale = false;
        self.publish_all(diagnostics)
    }

    /// Checks each open file alone. Gets the diagnostics of their errors and their projects.
    fn check_files(&self) -> (Diagnostics, Projects) {
        let mut diagnostics: Diagnostics = Diagnostics::default();
        let mut projects: Projects = Projects::default();
        for (key, file) in &self.files {
            let source: &str = file.source.as_str();
            let errors: Vec<Diagnostic> = SchemaFileChecker::new(&file.uri, source).check();
            if errors.is_empty()
                && let Some(path) = uri_path(&file.uri)
            {
                match RootFinder.root(path.as_path(), source) {
                    Some(root) => {
                        projects.roots.entry(root).or_default().insert(path);
                    }
                    None => projects.alone.push(path),
                }
            }
            diagnostics.insert(key.clone(), (file.uri.clone(), errors));
        }
        let mut remaining_alone: Vec<PathBuf> = Vec::default();
        for path in projects.alone {
            let enclosing: Option<PathBuf> = projects
                .roots
                .keys()
                .filter(|root: &&PathBuf| path.starts_with(root))
                .max_by_key(|root: &&PathBuf| root.components().count())
                .cloned();
            if let Some(root) = enclosing {
                projects.roots.entry(root).or_default().insert(path);
            } else {
                remaining_alone.push(path);
            }
        }
        projects.alone = remaining_alone;
        (diagnostics, projects)
    }

    /// Checks the `projects`, and adds their errors to the `diagnostics`.
    ///
    /// Gets their warnings and the cache folders of any unfetched git dependencies.
    fn check_projects(
        &self,
        projects: &Projects,
        diagnostics: &mut Diagnostics,
    ) -> (Warnings, BTreeSet<PathBuf>) {
        let sources: HashMap<PathBuf, &str> = self.sources();
        let checker: ProjectChecker = ProjectChecker::new(&sources);
        let mut warnings: Warnings = Warnings::default();
        let mut pending: BTreeSet<PathBuf> = BTreeSet::default();
        for (root, members) in &projects.roots {
            match checker.check_root(root.as_path()) {
                Ok(found) => add_file_warnings(&mut warnings, found),
                Err(error) => {
                    if let CompileError::DependencyNotFetched {
                        folder: Some(folder),
                        ..
                    } = &error
                    {
                        pending.insert(folder.clone());
                    }
                    self.add_project_error(diagnostics, members, &error);
                }
            }
        }
        for path in &projects.alone {
            match checker.check_alone(path.as_path()) {
                Ok(found) => add_file_warnings(&mut warnings, found),
                Err(error) if is_reserved_mod_name(&error) => {}
                Err(error) => {
                    if let CompileError::DependencyNotFetched {
                        folder: Some(folder),
                        ..
                    } = &error
                    {
                        pending.insert(folder.clone());
                    }
                    let members: BTreeSet<PathBuf> = BTreeSet::from([path.clone()]);
                    self.add_project_error(diagnostics, &members, &error);
                }
            }
        }
        (warnings, pending)
    }

    /// Adds the diagnostics of the `error` of a project to the `diagnostics`.
    ///
    /// The `members` are the paths of the open files of the project.
    ///
    /// # Note
    /// - An open file that isn't a member is left to its own project.
    /// - An error of a file that isn't open is read from the file.
    /// - An error of a folder is left out.
    fn add_project_error(
        &self,
        diagnostics: &mut Diagnostics,
        members: &BTreeSet<PathBuf>,
        error: &CompileError,
    ) {
        let path: &Path = error.path();
        let (uri, source): (Uri, Cow<'_, str>) = match self.open_paths().get(path) {
            Some(file) if members.contains(path) => {
                (file.uri.clone(), Cow::Borrowed(file.source.as_str()))
            }
            Some(_) => return,
            None => match (path_uri(path), std::fs::read_to_string(path)) {
                (Some(uri), Ok(source)) => (uri, Cow::Owned(source)),
                _ => return,
            },
        };
        let found: Vec<Diagnostic> =
            SchemaFileChecker::new(&uri, source.as_ref()).project_diagnostics(error);
        let (_, file): &mut FileDiagnostics = diagnostics
            .entry(uri_key(&uri))
            .or_insert_with(|| (uri.clone(), Vec::default()));
        for diagnostic in found {
            if !file.contains(&diagnostic) {
                file.push(diagnostic);
            }
        }
    }

    /// Adds the `warnings` of each open file to the `diagnostics`. (see [WarningFinder])
    fn add_warnings(&self, diagnostics: &mut Diagnostics, warnings: &Warnings) {
        let sources: HashMap<PathBuf, &str> = self.sources();
        let indexes: Vec<Rc<ProjectIndex>> = self.project_indexes(&sources);
        for (path, file) in self.open_paths() {
            let Some(index) = indexes
                .iter()
                .find(|index: &&Rc<ProjectIndex>| index.file(path.as_path()).is_some())
            else {
                continue;
            };
            let found: Vec<Diagnostic> = WarningFinder::new(index.as_ref())
                .find(path.as_path(), file_warnings(warnings, &path));
            diagnostics
                .entry(uri_key(&file.uri))
                .or_insert_with(|| (file.uri.clone(), Vec::default()))
                .1
                .extend(found);
        }
    }
}

impl LanguageServer {
    //! Publish

    /// Publishes the `diagnostics` of each file.
    ///
    /// # Note
    /// - The diagnostics of an open file are always published.
    /// - The diagnostics of any other file are published when they changed.
    /// - So a file that had diagnostics and has none now gets empty ones.
    fn publish_all(&mut self, mut diagnostics: Diagnostics) -> Result<(), LspError> {
        for (key, (uri, _)) in &self.published {
            diagnostics
                .entry(key.clone())
                .or_insert_with(|| (uri.clone(), Vec::default()));
        }
        for (key, (uri, found)) in diagnostics {
            let version: Option<i32> = self.files.get(&key).map(|file: &OpenFile| file.version);
            if version.is_none() && self.is_published(key.as_str(), found.as_slice()) {
                continue;
            }
            self.publish(uri.clone(), found.clone(), version)?;
            if found.is_empty() {
                self.published.remove(&key);
            } else {
                self.published.insert(key, (uri, found));
            }
        }
        Ok(())
    }

    /// Checks if the `diagnostics` of the file with the URI `key` are the ones it has now.
    fn is_published(&self, key: &str, diagnostics: &[Diagnostic]) -> bool {
        match self.published.get(key) {
            Some((_, published)) => published == diagnostics,
            None => diagnostics.is_empty(),
        }
    }

    /// Publishes the `diagnostics` of the file at the `uri` with the `version`.
    fn publish(
        &self,
        uri: Uri,
        diagnostics: Vec<Diagnostic>,
        version: Option<i32>,
    ) -> Result<(), LspError> {
        let params: PublishDiagnosticsParams =
            PublishDiagnosticsParams::new(uri, diagnostics, version);
        let notification: Notification =
            Notification::new(PublishDiagnostics::METHOD.to_string(), params);
        self.send(Message::Notification(notification))
    }
}

/// Gets the `warnings` of the schema file at the `path`.
pub(super) fn file_warnings<'a>(warnings: &'a Warnings, path: &Path) -> &'a [LinkWarning] {
    warnings.get(path).map_or(&[], Vec::as_slice)
}

/// Adds the warnings of each of the `found` schema files to the `warnings`.
fn add_file_warnings(warnings: &mut Warnings, found: Vec<FileWarnings>) {
    for file in found {
        warnings
            .entry(file.path().to_path_buf())
            .or_default()
            .extend(file.findings().iter().cloned());
    }
}

/// Checks if the `error` is a reserved mod name, which a file checked alone doesn't have.
fn is_reserved_mod_name(error: &CompileError) -> bool {
    let CompileError::Gen { error, .. } = error else {
        return false;
    };
    matches!(**error, GenError::ReservedModName { .. })
}
