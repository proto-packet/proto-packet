use crate::go::GoGenerator;
use crate::{GenError, ServiceClients, imported_mod_paths};
use proto_packet_tree::{LinkedProject, ModPath, ModPathRef};
use std::collections::{BTreeMap, BTreeSet};

impl GoGenerator {
    //! Check Imports

    /// Checks that no schema files use each other's types in a loop, since Go packages can't
    /// import each other in a loop.
    ///
    /// # Note
    /// - A loop starts with its smallest mod path, and the smallest loop of each start is found.
    pub(crate) fn check_imports(&self, project: &LinkedProject) -> Result<(), GenError> {
        let clients: ServiceClients = ServiceClients::new(project);
        let imports: BTreeMap<&ModPath, BTreeSet<ModPath>> = project
            .schema_files()
            .map(|(mod_path, schema_file)| {
                let imports: BTreeSet<ModPath> =
                    imported_mod_paths(mod_path.to_ref(), schema_file, &clients)
                        .into_iter()
                        .map(ModPathRef::into_owned)
                        .collect();
                (mod_path, imports)
            })
            .collect();
        for start in imports.keys() {
            if let Some(path) = Self::find_loop(&imports, start) {
                return Err(GenError::ImportLoop {
                    language: Self::LANGUAGE,
                    mod_path: (*start).clone(),
                    mod_paths: path,
                });
            }
        }
        Ok(())
    }

    /// Finds the shortest loop of imports from the `start` back to it.
    ///
    /// # Note
    /// - The loop has each mod path once, from the `start`.
    fn find_loop(
        imports: &BTreeMap<&ModPath, BTreeSet<ModPath>>,
        start: &ModPath,
    ) -> Option<Vec<ModPath>> {
        let mut previous: BTreeMap<&ModPath, &ModPath> = BTreeMap::default();
        let mut queue: std::collections::VecDeque<&ModPath> = [start].into();
        while let Some(current) = queue.pop_front() {
            for next in imports.get(current).into_iter().flatten() {
                if next == start {
                    let mut path: Vec<ModPath> = vec![current.clone()];
                    let mut at: &ModPath = current;
                    while let Some(before) = previous.get(at) {
                        path.push((*before).clone());
                        at = before;
                    }
                    path.reverse();
                    return Some(path);
                }
                if !previous.contains_key(next) && next != start {
                    previous.insert(next, current);
                    queue.push_back(next);
                }
            }
        }
        None
    }
}
