//! Completed collection coverage, separate from checkpoints and the display timestamp.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

const BASELINE_VERSION: u32 = 2;
static BASELINE_WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    #[serde(default)]
    version: u32,
    floors: BTreeMap<String, u64>,
    #[serde(default)]
    order: BTreeMap<String, NewestFirst>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct NewestFirst {
    oldest: Option<u64>,
    unreliable: bool,
}

impl NewestFirst {
    /// Fail open on unknown timestamps or ordering changes. An empty page is
    /// handled by the endpoint's own pagination rules.
    pub fn beyond(&mut self, cutoff: u64, times: impl IntoIterator<Item = u64>) -> bool {
        if cutoff == 0 || self.unreliable {
            return false;
        }
        let mut nonempty = false;
        for time in times {
            if time == 0 || self.oldest.is_some_and(|previous| previous < time) {
                self.unreliable = true;
                return false;
            }
            nonempty = true;
            self.oldest = Some(time);
        }
        nonempty && self.oldest.is_some_and(|oldest| oldest <= cutoff)
    }
}

#[derive(Serialize, Deserialize)]
struct Baseline {
    version: u32,
    covered_through: BTreeMap<String, u64>,
}

impl Baseline {
    fn empty() -> Self {
        Self {
            version: BASELINE_VERSION,
            covered_through: BTreeMap::new(),
        }
    }
}

/// A zero floor means no incremental filter. Unknown times cannot prove a record is new.
pub fn after_full(timestamp: u64, floor: u64) -> bool {
    floor == 0 || timestamp > floor
}

pub fn now() -> u64 {
    chrono::Utc::now().timestamp().max(0) as u64
}

fn baseline_path(root: &Path, uid: u64) -> Result<PathBuf> {
    Ok(crate::checkpoint::data_dir()?
        .join("incremental")
        .join(crate::library::id_for_archive(root)?)
        .join(format!("{uid}.json")))
}

fn read(path: &Path) -> Result<Baseline> {
    match std::fs::read(path) {
        Ok(bytes) => {
            let baseline: Baseline = serde_json::from_slice(&bytes).context("增量基线损坏")?;
            if baseline.version == 1 {
                // v1 mixed full and incremental watermarks; their provenance cannot be recovered.
                return Ok(Baseline::empty());
            }
            anyhow::ensure!(baseline.version == BASELINE_VERSION, "增量基线版本不支持");
            Ok(baseline)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Baseline::empty()),
        Err(error) => Err(error.into()),
    }
}

impl Run {
    pub fn prepare(
        root: &Path,
        uid: u64,
        use_incremental: bool,
        keys: Vec<String>,
    ) -> Result<Option<Self>> {
        if keys.is_empty() {
            return Ok(None);
        }
        let baseline = read(&baseline_path(root, uid)?)?;
        Ok(Some(Self::from_baseline(
            now(),
            baseline,
            use_incremental,
            keys,
        )))
    }

    fn from_baseline(
        started_at: u64,
        baseline: Baseline,
        use_incremental: bool,
        keys: Vec<String>,
    ) -> Self {
        let floors = keys
            .into_iter()
            .map(|key| {
                let floor = baseline
                    .covered_through
                    .get(&key)
                    .copied()
                    .filter(|time| use_incremental && *time <= started_at)
                    .unwrap_or(0);
                (key, floor)
            })
            .collect();
        Self {
            version: BASELINE_VERSION,
            floors,
            order: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(key: String, floor: u64) -> Self {
        Self {
            version: BASELINE_VERSION,
            floors: BTreeMap::from([(key, floor)]),
            order: BTreeMap::new(),
        }
    }

    pub fn floor(&self, key: &str) -> u64 {
        self.floors.get(key).copied().unwrap_or(0)
    }

    pub fn beyond(&mut self, key: &str, times: impl IntoIterator<Item = u64>) -> bool {
        self.beyond_for(key, key, times)
    }

    pub fn beyond_for(
        &mut self,
        key: &str,
        stream: &str,
        times: impl IntoIterator<Item = u64>,
    ) -> bool {
        let floor = self.floor(key);
        floor > 0
            && self
                .order
                .entry(stream.into())
                .or_default()
                .beyond(floor, times)
    }

    pub fn summary(&self) -> String {
        let incremental = self.floors.values().filter(|floor| **floor > 0).count();
        format!(
            "采集范围：增量 {incremental} 项 · 全量 {} 项",
            self.floors.len() - incremental
        )
    }

    pub fn commit(&self, root: &Path, uid: u64) -> Result<()> {
        self.commit_to(&baseline_path(root, uid)?, now())
    }

    pub fn commit_matching(
        &self,
        root: &Path,
        uid: u64,
        complete: impl Fn(&str) -> bool,
    ) -> Result<()> {
        self.commit_matching_to(&baseline_path(root, uid)?, now(), complete)
    }

    fn commit_to(&self, path: &Path, completed_at: u64) -> Result<()> {
        self.commit_matching_to(path, completed_at, |_| true)
    }

    fn commit_matching_to(
        &self,
        path: &Path,
        completed_at: u64,
        complete: impl Fn(&str) -> bool,
    ) -> Result<()> {
        let mut keys = self
            .floors
            .iter()
            .filter(|(key, floor)| **floor == 0 && complete(key))
            .peekable();
        if self.version != BASELINE_VERSION || keys.peek().is_none() {
            return Ok(());
        }
        let _guard = BASELINE_WRITE.lock().unwrap();
        let mut baseline = read(path)?;
        for (key, _) in keys {
            let covered = baseline.covered_through.entry(key.clone()).or_default();
            *covered = (*covered).max(completed_at);
        }
        crate::secure::write_config(path, &serde_json::to_value(baseline)?)
    }
}

pub fn creator_key(ty: u32, replies: bool) -> String {
    format!("creator:{ty}:{replies}")
}

pub fn work_key(ty: u32, aid: u64, replies: bool) -> String {
    format!("work:{ty}:{aid}:{replies}")
}

pub fn message_key(category: &str) -> String {
    format!("messages:{category}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_timestamp_is_excluded_and_bad_order_disables_early_exit() {
        let mut order = NewestFirst::default();
        assert!(order.beyond(100, [130, 100]));
        assert!(after_full(101, 100));
        assert!(!after_full(100, 100));
        assert!(!after_full(0, 100));
        let mut order = NewestFirst::default();
        assert!(!order.beyond(100, [150, 110]));
        assert!(!order.beyond(100, [120, 50]));
        assert!(!order.beyond(100, [40, 30]));
        assert!(!NewestFirst::default().beyond(100, [90, 0]));
    }

    #[test]
    fn only_full_scopes_update_their_completion_boundary() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("baseline.json");
        let another = tmp.path().join("another-account.json");
        let full = Run::from_baseline(1_000_000, read(&path).unwrap(), false, vec!["video".into()]);
        assert_eq!(full.floor("video"), 0);
        full.commit_to(&path, 1_010_000).unwrap();
        let next = Run::from_baseline(
            1_200_000,
            read(&path).unwrap(),
            true,
            vec!["video".into(), "likes".into()],
        );
        assert_eq!(next.floor("video"), 1_010_000);
        assert_eq!(next.floor("likes"), 0);
        let restored: Run = serde_json::from_value(serde_json::to_value(&next).unwrap()).unwrap();
        assert_eq!(restored.floor("video"), next.floor("video"));
        next.commit_to(&path, 1_210_000).unwrap();
        let baseline = read(&path).unwrap();
        assert_eq!(baseline.covered_through["video"], 1_010_000);
        assert_eq!(baseline.covered_through["likes"], 1_210_000);
        assert!(read(&another).unwrap().covered_through.is_empty());
    }

    #[test]
    fn legacy_baseline_cannot_authorize_an_incremental_run() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("baseline.json");
        std::fs::write(&path, br#"{"version":1,"covered_through":{"video":100}}"#).unwrap();
        let run = Run::from_baseline(200, read(&path).unwrap(), true, vec!["video".into()]);
        assert_eq!(run.floor("video"), 0);
    }
}
