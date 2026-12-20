use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

const SAVE_HEADER: &str = "project-velocity-best-run-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunRecord {
    pub score: u32,
    pub wave: u32,
    pub elapsed_millis: u64,
    pub arena_seed: u64,
}

impl RunRecord {
    fn encode(self) -> String {
        format!(
            "{SAVE_HEADER}\nscore={}\nwave={}\nelapsed_millis={}\narena_seed={}\n",
            self.score, self.wave, self.elapsed_millis, self.arena_seed
        )
    }

    fn decode(contents: &str) -> io::Result<Self> {
        let mut lines = contents.lines();
        if lines.next() != Some(SAVE_HEADER) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported save version"));
        }
        fn value<T: std::str::FromStr>(line: Option<&str>, key: &str) -> io::Result<T> {
            let raw = line
                .and_then(|line| line.strip_prefix(key))
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing save field"))?;
            raw.parse()
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid save value"))
        }
        let score = value(lines.next(), "score=")?;
        let wave = value(lines.next(), "wave=")?;
        let elapsed_millis = value(lines.next(), "elapsed_millis=")?;
        let arena_seed = value(lines.next(), "arena_seed=")?;
        if lines.next().is_some() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected save data"));
        }
        Ok(Self { score, wave, elapsed_millis, arena_seed })
    }
}

fn save_path() -> io::Result<PathBuf> {
    let base = if let Some(path) = env::var_os("XDG_STATE_HOME") {
        PathBuf::from(path)
    } else if let Some(home) = env::var_os("HOME") {
        PathBuf::from(home).join(".local").join("state")
    } else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no user state directory available"));
    };
    Ok(base.join("project-velocity").join("best-run.v1"))
}

pub fn save_best_run(record: &RunRecord) -> io::Result<()> {
    save_best_run_at(&save_path()?, record)
}

fn save_best_run_at(path: &Path, record: &RunRecord) -> io::Result<()> {
    if let Ok(contents) = fs::read_to_string(path)
        && let Ok(existing) = RunRecord::decode(&contents)
        && existing.score >= record.score
    {
        return Ok(());
    }
    let directory = path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "save path has no parent directory")
    })?;
    fs::create_dir_all(directory)?;
    let temporary = directory.join(format!(".best-run-{}.tmp", std::process::id()));
    let mut file = File::create(&temporary)?;
    file.write_all(record.encode().as_bytes())?;
    file.sync_all()?;
    fs::rename(temporary, path)
}

pub fn load_best_run() -> io::Result<Option<RunRecord>> {
    match fs::read_to_string(save_path()?) {
        Ok(contents) => RunRecord::decode(&contents).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_record_round_trips_versioned_text() {
        let record = RunRecord {
            score: 12_500,
            wave: 9,
            elapsed_millis: 234_567,
            arena_seed: 0x1234_ABCD,
        };
        assert_eq!(RunRecord::decode(&record.encode()).unwrap(), record);
    }

    #[test]
    fn save_only_replaces_the_best_scoring_record() {
        let directory = env::temp_dir().join(format!("project-velocity-save-test-{}", std::process::id()));
        let path = directory.join("best-run.v1");
        let _ = fs::remove_dir_all(&directory);
        let first = RunRecord { score: 100, wave: 2, elapsed_millis: 10_000, arena_seed: 7 };
        let lower = RunRecord { score: 80, wave: 3, elapsed_millis: 12_000, arena_seed: 8 };
        let higher = RunRecord { score: 150, wave: 4, elapsed_millis: 15_000, arena_seed: 9 };

        save_best_run_at(&path, &first).unwrap();
        save_best_run_at(&path, &lower).unwrap();
        assert_eq!(RunRecord::decode(&fs::read_to_string(&path).unwrap()).unwrap(), first);
        save_best_run_at(&path, &higher).unwrap();
        assert_eq!(RunRecord::decode(&fs::read_to_string(&path).unwrap()).unwrap(), higher);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn run_record_rejects_unknown_versions_and_corruption() {
        assert!(RunRecord::decode("project-velocity-best-run-v0\n").is_err());
        assert!(RunRecord::decode("project-velocity-best-run-v1\nscore=NaN\n").is_err());
    }
}
