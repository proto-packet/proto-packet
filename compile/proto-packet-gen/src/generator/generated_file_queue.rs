use crate::GeneratedFile;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A thread-safe queue of generated files.
#[must_use]
#[derive(Debug, Default)]
pub struct GeneratedFileQueue {
    files: Mutex<VecDeque<GeneratedFile>>,
}

impl GeneratedFileQueue {
    //! Queue

    /// Pushes the `file` onto the back of the queue.
    pub fn push(&self, file: GeneratedFile) {
        self.files().push_back(file);
    }

    /// Pops the file from the front of the queue.
    pub fn pop(&self) -> Option<GeneratedFile> {
        self.files().pop_front()
    }
}

impl GeneratedFileQueue {
    //! Lock

    /// Locks the files.
    fn files(&self) -> MutexGuard<'_, VecDeque<GeneratedFile>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
