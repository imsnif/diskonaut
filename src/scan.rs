use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

pub(crate) fn walk_dir<E: Send>(
    root: &Path,
    ignored_paths: Vec<PathBuf>,
    report: impl Fn(io::Result<(Metadata, PathBuf)>) -> Result<(), E> + Sync,
) -> Result<(), E> {
    let ignored_paths: HashSet<_> = ignored_paths
        .into_iter()
        .map(|path| root.join(path))
        .collect();
    if ignored_paths.contains(root) {
        return Ok(());
    }

    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) => return report(Err(error)),
    };
    let root_is_dir = if metadata.file_type().is_symlink() {
        match fs::metadata(root) {
            Ok(target) => target.is_dir(),
            Err(error) => return report(Err(error)),
        }
    } else {
        metadata.is_dir()
    };
    report(Ok((metadata, root.to_path_buf())))?;
    if !root_is_dir {
        return Ok(());
    }

    let scan_dir = |dir: PathBuf| -> Result<Vec<PathBuf>, E> {
        let mut children = Vec::new();
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                report(Err(error))?;
                return Ok(children);
            }
        };
        for entry in entries {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => {
                    report(Err(error))?;
                    continue;
                }
            };
            // Reject excluded names before any lookup or descent into that path.
            if ignored_paths.contains(&path) {
                continue;
            }
            match fs::symlink_metadata(&path) {
                Ok(metadata) => {
                    if metadata.is_dir() {
                        children.push(path.clone());
                    }
                    report(Ok((metadata, path)))?;
                }
                Err(error) => report(Err(error))?,
            }
        }
        Ok(children)
    };

    let batch_size = if crate::SHOULD_SCAN_HD_FILES_IN_MULTIPLE_THREADS {
        rayon::current_num_threads()
    } else {
        1
    };
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if batch_size == 1 || pending.is_empty() {
            pending.extend(scan_dir(dir)?);
        } else {
            let start = pending.len().saturating_sub(batch_size - 1);
            let mut batch = pending.split_off(start);
            batch.push(dir);
            let children: Result<Vec<_>, E> = batch.into_par_iter().map(&scan_dir).collect();
            pending.extend(children?.into_iter().flatten());
        }
    }
    Ok(())
}
