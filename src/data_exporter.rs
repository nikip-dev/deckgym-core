use crate::actions::Action;
use crate::simulation_event_handler::SimulationEventHandler;
use crate::state::{GameOutcome, State};
use log::warn;
use serde::{Deserialize, Serialize};
use std::fs;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Struct to hold the exported data point (state, action pair)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedDataPoint {
    pub game_id: String,
    pub ply: u32,
    pub actor: usize,
    pub state: State,
    pub playable_actions: Vec<Action>,
    pub chosen_action: Action,
}

/// Event handler that exports (state, action) pairs to JSON files
pub struct DataExporter {
    output_folder: PathBuf,
    ply_counter: u32,
    current_game_id: Option<Uuid>,
}

impl DataExporter {
    pub fn new(output_folder: PathBuf) -> Self {
        Self {
            output_folder,
            ply_counter: 0,
            current_game_id: None,
        }
    }
}

impl SimulationEventHandler for DataExporter {
    fn on_game_start(&mut self, game_id: Uuid) {
        self.current_game_id = Some(game_id);
        self.ply_counter = 0;

        // Create folder for this game
        let game_folder = self.output_folder.join(game_id.to_string());
        if let Err(e) = fs::create_dir_all(&game_folder) {
            warn!("Failed to create game folder {:?}: {}", game_folder, e);
        }
    }

    fn on_action(
        &mut self,
        game_id: Uuid,
        state_before_action: &State,
        actor: usize,
        playable_actions: &[Action],
        action: &Action,
    ) {
        let game_folder = self.output_folder.join(game_id.to_string());

        // Create data point
        let data_point = ExportedDataPoint {
            game_id: game_id.to_string(),
            ply: self.ply_counter,
            actor,
            state: state_before_action.clone(),
            playable_actions: playable_actions.to_vec(),
            chosen_action: action.clone(),
        };

        // Write to file
        let file_path = game_folder.join(format!("ply_{:04}.json", self.ply_counter));
        match serde_json::to_string_pretty(&data_point) {
            Ok(json) => {
                if let Err(e) = fs::write(&file_path, json) {
                    warn!("Failed to write ply file {:?}: {}", file_path, e);
                }
            }
            Err(e) => {
                warn!(
                    "Failed to serialize data point for ply {}: {}",
                    self.ply_counter, e
                );
            }
        }

        self.ply_counter += 1;
    }

    fn on_game_end(&mut self, _game_id: Uuid, _state: State, _result: Option<GameOutcome>) {
        // Reset for next game
        self.ply_counter = 0;
        self.current_game_id = None;
    }

    fn on_simulation_end(&mut self) {
        warn!(
            "Data export complete. Data written to: {:?}",
            self.output_folder
        );
    }

    fn merge(&mut self, _other: &dyn SimulationEventHandler) {
        // DataExporter doesn't need to merge data since each thread
        // writes to separate game folders. No aggregation needed.
    }
}

/// One line of the JSONL export: the existing (state, action) fields, plus whether
/// the ply was forced (`playable_actions.len() == 1`, so `game.rs`'s `play_tick`
/// picked the only option instead of asking a player to decide). Forced plies are
/// not real decisions and would otherwise dilute a behaviour-cloning loss with
/// non-choices, so the loader needs a cheap way to filter them.
///
/// `#[serde(flatten)]` reuses `ExportedDataPoint` as-is instead of duplicating its
/// fields, so the per-file and per-line exporters cannot drift out of sync.
#[derive(Debug, Clone, Serialize)]
struct JsonlDataPoint<'a> {
    #[serde(flatten)]
    point: &'a ExportedDataPoint,
    forced: bool,
}

/// Event handler that exports (state, action) pairs as one compact JSON line per
/// ply, appended to a single shared file. Practical alternative to `DataExporter`
/// for large exports: at ~126 plies/game, 10k games as one-file-per-ply is ~1.3M
/// small files, which is unusable on Windows; JSONL is one file, one line per ply.
///
/// Per `SimulationEventHandler`'s doc comment, one instance of this type is
/// constructed per game (not per thread), and `Simulation::run` drives games
/// concurrently across a rayon thread pool when `--parallel` is set — so
/// `on_action` calls from *different games* genuinely run on different OS threads
/// at the same time. All instances share one `Arc<Mutex<BufWriter<File>>>` opened
/// once by `register_data_exporter_jsonl`; the mutex is what makes concurrent
/// `on_action` calls from different games safe to interleave into one file without
/// tearing a line. Only the "main" instance built for `Simulation::run`'s own
/// bookkeeping ever receives `on_simulation_end`, which is where the shared writer
/// gets its final flush.
pub struct JsonlDataExporter {
    writer: Arc<Mutex<BufWriter<File>>>,
    ply_counter: u32,
}

impl JsonlDataExporter {
    pub fn new(writer: Arc<Mutex<BufWriter<File>>>) -> Self {
        Self {
            writer,
            ply_counter: 0,
        }
    }

    /// Open (or create) `path` for appending and wrap it for sharing across the
    /// per-game handler instances that `Simulation::run` constructs. Append mode
    /// matters because `simulate_against_folder` calls `simulate()` once per enemy
    /// deck with the same path: each call must add to the file, not truncate it.
    pub fn open(path: &Path) -> std::io::Result<Arc<Mutex<BufWriter<File>>>> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Arc::new(Mutex::new(BufWriter::new(file))))
    }
}

impl SimulationEventHandler for JsonlDataExporter {
    fn on_game_start(&mut self, _game_id: Uuid) {
        self.ply_counter = 0;
    }

    fn on_action(
        &mut self,
        game_id: Uuid,
        state_before_action: &State,
        actor: usize,
        playable_actions: &[Action],
        action: &Action,
    ) {
        let point = ExportedDataPoint {
            game_id: game_id.to_string(),
            ply: self.ply_counter,
            actor,
            state: state_before_action.clone(),
            playable_actions: playable_actions.to_vec(),
            chosen_action: action.clone(),
        };
        let line = JsonlDataPoint {
            point: &point,
            forced: playable_actions.len() == 1,
        };

        match serde_json::to_string(&line) {
            Ok(json) => {
                let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
                if let Err(e) = writeln!(writer, "{}", json) {
                    warn!("Failed to write JSONL ply line for game {}: {}", game_id, e);
                }
            }
            Err(e) => {
                warn!(
                    "Failed to serialize JSONL data point for ply {}: {}",
                    self.ply_counter, e
                );
            }
        }

        self.ply_counter += 1;
    }

    fn on_game_end(&mut self, _game_id: Uuid, _state: State, _result: Option<GameOutcome>) {
        self.ply_counter = 0;
        // Flush per game, not per line: bounds how much a crash mid-run can lose
        // without paying a syscall per ply.
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.flush();
        }
    }

    fn on_simulation_end(&mut self) {
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.flush();
        }
    }

    fn merge(&mut self, _other: &dyn SimulationEventHandler) {
        // Nothing to merge: every instance shares one Arc<Mutex<..>> and already
        // wrote straight to the same file.
    }
}
