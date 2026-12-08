use proto_packet_tree::{ModNameRef, ModPathRef};
use std::path::{Path, PathBuf};

/// Gets the folder of the `mod_path`, with a folder for each mod name named by the `folder_name`.
pub(crate) fn mod_folder<'a, F, S>(mod_path: ModPathRef<'a>, folder_name: F) -> PathBuf
where
    F: FnMut(ModNameRef<'a>) -> S,
    S: AsRef<Path>,
{
    mod_path.mod_names().map(folder_name).collect()
}
