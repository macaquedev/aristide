//! Aristide-native composite organs: a small TOML file that *is* an
//! organ, pointing at big sample sets elsewhere.
//!
//! The file declares manuals out of thin air, pulls stops or whole
//! divisions from any number of source sets (loading only the ranks it
//! actually uses), places them on any manual, defines couplers across
//! all of it, and carries the instrument-wide settings a sidecar would
//! (tuning, wind, reverb…) plus its own MIDI wiring. Source sets are
//! read, never modified, and never need converting: a three-line file
//! naming one source and pulling nothing is that whole organ.
//!
//! ```toml
//! name = "Frankenorgan"
//!
//! [sources]
//! anne = "../sets/st-anne/demo.organ"     # relative to this file
//! gib = "/sets/giubiasco/giubiasco.organ"
//!
//! [[manual]]
//! name = "Great"
//! low = "C2"          # optional; omitted, the compass wraps what lands
//! high = "C7"
//!
//! [[division]]        # a whole division, stops and all
//! from = "gib"
//! manual = "hauptwerk"
//! on = "Great"        # omit to create a manual named like the source's
//! except = ["Cymbale*"]                    # pulled minus these stops
//! rename = { "Montre 8" = "Principal 8" }  # per-stop console names
//!
//! [[stop]]            # one stop, surgically
//! from = "anne"
//! stop = "trompette"
//! on = "Great"
//! rename = "Trompette royale"
//!
//! [[couplers.define]] # cross-source couplers, same syntax as sidecars
//! name = "Great sub"
//! [[couplers.define.route]]
//! from = "Great"
//! to = "Great"
//! shift = -12
//!
//! [[midi.input]]      # this file owns its rig wiring
//! manual = "Great"
//! device = "KeyLab 61"
//! channel = 1
//! ```
//!
//! A file that declares nothing — no `[[manual]]`, `[[stop]]` or
//! `[[division]]` — takes every source whole, so wrapping an existing
//! GrandOrgue or Hauptwerk set as an Aristide organ is just `name`
//! plus one `[sources]` line. The moment the file declares any shape
//! of its own, sources contribute only what is pulled (a declared
//! manual with no pulls stays empty rather than having the whole set
//! dumped onto the instrument mid-edit).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use aristide_model::{
    Coupler, Enclosure, HexLayout, Manual, ManualId, ManualKind, Organ, PipeSource, Rank, RankId,
    RankRange, Stop, StopId, Windchest,
};

use crate::sidecar::{self, KeySpec, Sidecar};

#[derive(Debug, thiserror::Error)]
pub enum InstrumentError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("source {alias:?} ({path}): {message}", path = .path.display())]
    Source {
        alias: String,
        path: PathBuf,
        message: String,
    },
}

fn invalid(message: impl Into<String>) -> InstrumentError {
    InstrumentError::Invalid(message.into())
}

/// The file as written. Sections not listed here are the sidecar's,
/// carried through verbatim — a composite is its own sidecar.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub name: String,
    /// Written by adoption: this file is a sample set's own organ,
    /// the inventory of what the set defines, kept as the set defines
    /// it. An adopted organ takes the player's own settings (wiring,
    /// room, whole-instrument pitch, console layout) but refuses
    /// changes to the instrument itself — those mean saving it under
    /// a different name first, and the copy drops the flag.
    #[serde(default)]
    pub adopted: bool,
    /// Alias → source set, relative to this file.
    #[serde(default)]
    pub sources: BTreeMap<String, SourceDef>,
    #[serde(default, rename = "manual")]
    pub manuals: Vec<ManualDef>,
    #[serde(default, rename = "division")]
    pub divisions: Vec<DivisionPull>,
    #[serde(default, rename = "stop")]
    pub stops: Vec<StopPull>,
    #[serde(default, rename = "blank")]
    pub blanks: Vec<BlankStop>,
    #[serde(default, rename = "move")]
    pub moves: Vec<MoveDef>,
    /// Swell boxes of the file's own devising (`[[enclosure]]`), on
    /// top of whatever boxes the sources carry in.
    #[serde(default, rename = "enclosure")]
    pub enclosure_defs: Vec<EnclosureDef>,
    #[serde(default)]
    pub midi: MidiDef,
    #[serde(default)]
    pub registration: sidecar::Registration,
    #[serde(default)]
    pub wind: sidecar::Wind,
    #[serde(default)]
    pub tremulant: Option<sidecar::Tremulant>,
    /// Deprecated: see [`sidecar::Sidecar::samples`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples: Option<sidecar::SamplesConfig>,
    #[serde(default)]
    pub tuning: sidecar::TuningConfig,
    #[serde(default)]
    pub reverb: sidecar::ReverbConfig,
    #[serde(default)]
    pub noises: sidecar::NoisesConfig,
    /// Absent on existing organs, which fade the end of each release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_end_fade: Option<bool>,
    #[serde(default)]
    pub enclosures: sidecar::EnclosuresConfig,
    #[serde(default)]
    pub couplers: sidecar::CouplersConfig,
    #[serde(default)]
    pub routing: sidecar::RoutingConfig,
    #[serde(default)]
    pub voicing: sidecar::VoicingConfig,
    #[serde(default, rename = "rule", skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<sidecar::RuleDef>,
    /// Where the console's movable panels sit on the canvas — purely
    /// cosmetic, never read by anything that assembles the instrument.
    #[serde(default)]
    pub console: ConsoleDef,
    /// The combination action's memory: generals, divisionals, the
    /// stepper's frames and the crescendo's stages. Player usage, not
    /// instrument — it lands in the organ's own file like the wiring.
    #[serde(default)]
    pub combinations: CombinationsDef,
}

/// One `[sources]` entry: a bare path, or a table adding options.
///
/// `layout = true` registers the source's windchests and enclosures up
/// front, whole and in the source's own order, even when the pulls are
/// selective — so chest numbers (`[tremulant] chests`…) and enclosure
/// order keep meaning exactly what they mean in the source. Adoption
/// writes it, which is what keeps an inventory of per-stop pulls
/// loading identically to the set itself. Without it, selective pulls
/// carry only the chests and boxes their pipes actually touch.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum SourceDef {
    Path(PathBuf),
    Detailed {
        path: PathBuf,
        #[serde(default)]
        layout: bool,
        /// A tuning of this set's own (`[sources.<alias>.tuning]`),
        /// apart from the instrument's — its stops play it unless
        /// their division has one of its own or they are pinned.
        #[serde(default)]
        tuning: Option<sidecar::TuningOverride>,
    },
}

impl SourceDef {
    pub fn path(&self) -> &Path {
        match self {
            SourceDef::Path(path) => path,
            SourceDef::Detailed { path, .. } => path,
        }
    }

    pub fn layout(&self) -> bool {
        match self {
            SourceDef::Path(_) => false,
            SourceDef::Detailed { layout, .. } => *layout,
        }
    }

    pub fn tuning(&self) -> Option<&sidecar::TuningOverride> {
        match self {
            SourceDef::Path(_) => None,
            SourceDef::Detailed { tuning, .. } => tuning.as_ref().filter(|t| !t.is_empty()),
        }
    }
}

/// A manual declared by the composite. Compass is optional: omitted,
/// it wraps exactly what lands on the manual. A manual may also carry
/// a tuning of its own — temperament, concert pitch, transpose — so
/// merged sources can disagree about pitch (415 meantone against 440
/// equal); fields left out follow the instrument-wide `[tuning]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualDef {
    pub name: String,
    /// The keyboard's kind — `"pedal"`, `"manual"` (the default) or
    /// `"microtonal"` (a Terpstra-style hex key field). Consoles
    /// render the pedal at the bottom. An unrecognized kind warns and
    /// falls back to a hand keyboard: a typo must not brick the organ.
    pub kind: Option<String>,
    pub low: Option<KeySpec>,
    pub high: Option<KeySpec>,
    pub temperament: Option<String>,
    /// Divisions per octave of this manual's own (12 is the default
    /// and the only count where `temperament` means anything).
    pub edo: Option<u16>,
    /// This manual's own pitch anchor (see `[tuning] reference_key`);
    /// `a4_hz` is the older spelling of `reference_hz`.
    pub reference_key: Option<KeySpec>,
    #[serde(alias = "a4_hz")]
    pub reference_hz: Option<f64>,
    pub transpose: Option<i8>,
    /// A Scala `.scl` file (path, resolved against the organ file's
    /// directory) standing in for the temperament on this manual.
    pub scale: Option<String>,
    /// Its `.kbm` keyboard mapping; omitted, keys map linearly onto
    /// successive degrees with the reference key at `reference_hz`.
    pub keymap: Option<String>,
    /// `original` | `exact` — see `[tuning] pipes`.
    pub pipes: Option<String>,
    /// The pitch class a named temperament is centred on — see
    /// `[tuning] temperament_root`.
    pub temperament_root: Option<String>,
    /// The 12 custom deviations — see `[tuning] offsets`.
    pub offsets: Option<[f32; 12]>,
    /// A fine offset in cents — see `[tuning] offset_cents`.
    pub offset_cents: Option<f64>,
    /// The equal division's or steps collection's repeat interval —
    /// see `[tuning] period`.
    pub period: Option<f64>,
    /// An inline pitch collection — see `[tuning] steps`.
    pub steps: Option<Vec<f64>>,
    /// The key that plays step 1 of `steps` — see `[tuning] start_key`.
    pub start_key: Option<KeySpec>,
    /// A microtonal manual's hex-field layout (`hex = { rows = 5,
    /// right = 2, upright = 1, ... }`). Fields left out follow the
    /// derived default; the whole table left out means the default.
    pub hex: Option<HexDef>,
}

/// The isomorphic layout of a `kind = "microtonal"` manual's hex
/// field, as declared — every field optional, settled against the
/// manual's compass once that compass is known (see `resolve_hex`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HexDef {
    pub rows: Option<u8>,
    pub cols: Option<u8>,
    /// Key-number steps for one hex to the right / up-right — the two
    /// generators that make the board isomorphic (Bosanquet's whole
    /// tone and chroma, Wicki–Hayden's whole tone and fifth, …).
    pub right: Option<i16>,
    pub upright: Option<i16>,
    /// Key of the bottom-left hex: a number or a note name ("C2").
    pub anchor: Option<KeySpec>,
}

impl HexDef {
    /// A source manual's already-settled layout, carried whole.
    fn from_layout(layout: HexLayout) -> HexDef {
        HexDef {
            rows: Some(layout.rows),
            cols: Some(layout.cols),
            right: Some(layout.right),
            upright: Some(layout.upright),
            anchor: Some(KeySpec::Number(layout.anchor as i64)),
        }
    }
}

/// Move one stop between manuals, after all pulls: the stop named on
/// `from` lands on `to`, re-anchored by pitch. This is how the console
/// persists "move this stop" without rewriting the pulls that brought
/// it in.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveDef {
    pub stop: String,
    pub from: String,
    pub to: String,
}

/// A stop with no pipes of its own, for a rule to give it sound by
/// taking pipes from other stops. Placed after every pull.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlankStop {
    pub name: String,
    pub on: String,
}

/// Pull a whole division: every stop of one source manual.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DivisionPull {
    pub from: String,
    /// Source manual, by the usual name-pattern rules.
    pub manual: String,
    /// Composite manual it lands on; omitted, a new manual is created
    /// with the source manual's name and compass.
    pub on: Option<String>,
    /// Stops of the division left behind (name patterns) — how the
    /// console deletes or re-sources one stop of a whole-division pull
    /// without rewriting the pull as an inventory.
    #[serde(default)]
    pub except: Vec<String>,
    /// Per-stop console names: source stop name → what the drawknob
    /// says here. Exact names, not patterns — a rename means one stop.
    #[serde(default)]
    pub rename: BTreeMap<String, String>,
    /// Per-stop knob engravings: source stop name → the footage line
    /// on the drawknob face. `""` engraves nothing; absent, the face
    /// shows the footage the stop actually speaks at.
    #[serde(default)]
    pub pitch_label: BTreeMap<String, String>,
    /// Per-stop pipe sharing: source stop name → whether the stop
    /// speaks pipes of its own (`true` doubles pipes other stops
    /// already sound instead of sharing them). Absent, the source's
    /// own declaration (almost always shared) stands.
    #[serde(default)]
    pub own_pipes: BTreeMap<String, bool>,
    #[serde(default)]
    /// Inclusive played-key limits by source stop name, e.g. "C3..B4".
    pub compass: BTreeMap<String, String>,
}

/// Pull one stop (or every stop a pattern matches) onto a manual.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopPull {
    pub from: String,
    /// Restrict the stop pattern to one source manual's stops — two
    /// divisions routinely both have a "Bourdon 8", and an inventory
    /// must be able to mean exactly one of them.
    pub manual: Option<String>,
    pub stop: String,
    pub on: String,
    /// New console name; only applied when the pattern matched exactly
    /// one stop.
    pub rename: Option<String>,
    /// The footage line on the drawknob face; `""` engraves nothing.
    /// Absent, the face shows the footage the stop actually speaks at.
    /// Like `rename`, applied only to a single-stop match.
    pub pitch_label: Option<String>,
    /// Whether the stop speaks pipes of its own: `true` doubles pipes
    /// other stops already sound instead of sharing them. Absent, the
    /// source's own declaration (almost always shared) stands.
    pub own_pipes: Option<bool>,
    /// Inclusive played-key limit; absent preserves the source compass.
    pub compass: Option<String>,
}

/// A swell box of the composite's own devising: a name and the stops
/// (or whole manuals) whose pipes stand inside it. Enclosure is
/// physical — a box holds *pipes* — so a member stop encloses the
/// ranks its ranges actually sound; pipes it merely borrows stand
/// wherever their own rank does and stay outside. A windchest shared
/// between member and non-member ranks is split so the box closes
/// over exactly its own pipes and nothing else.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnclosureDef {
    pub name: String,
    /// Stop-name patterns, resolved on the assembled console.
    #[serde(default)]
    pub stops: Vec<String>,
    /// Manual-name patterns: every stop on them is a member.
    #[serde(default)]
    pub manuals: Vec<String>,
}

/// The composite's own MIDI wiring — this file is where the rig lives,
/// so bindings learned live are written back here.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiDef {
    /// Division name to digital keyboards. Zero is the pedalboard.
    #[serde(default)]
    pub connections: BTreeMap<String, Vec<usize>>,
    /// Producer-style channel suggestions, as in a sidecar.
    #[serde(default)]
    pub channels: Vec<String>,
    #[serde(default, rename = "input")]
    pub inputs: Vec<InputDef>,
    #[serde(default, rename = "control")]
    pub controls: Vec<ControlDef>,
}

/// One keyboard playing one manual — the file-side twin of the server's
/// learned assignment.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputDef {
    pub manual: String,
    pub device: String,
    pub channel: Option<u8>,
    pub low: Option<u8>,
    pub high: Option<u8>,
    #[serde(default)]
    pub transpose: i8,
    /// Pitch-bend range in semitones (absent = bends ignored; MPE
    /// members conventionally 48).
    #[serde(default)]
    pub bend: Option<f32>,
    /// Lumatone `.ltn` key-mapping path for a generalized keyboard.
    #[serde(default)]
    pub map: Option<String>,
}

/// One control binding: this message, from this device, does this.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlDef {
    pub device: String,
    pub channel: Option<u8>,
    pub trigger: String,
    pub action: String,
    pub manual: Option<String>,
}

/// The console canvas's own geometry: `[console.layout]` maps a panel
/// id (`"keyboard:<manual>"`, `"jamb:<manual>"`, `"couplers"`,
/// `"shoes"`) to where it sits — and, when the player has resized it,
/// how big it is (a sized jamb wraps its stops into columns).
/// `[console.order]` is each division's drawknob order, by console
/// stop name — and an entry `"coupler:<name>"` seats that coupler in
/// the division's jamb at that spot, a drawknob among the stops,
/// instead of on the coupler rail. Cosmetic only — an organ with none
/// of this, or with entries that no longer resolve, still loads and
/// plays identically; the console auto-lays-out whatever isn't placed
/// and shows unlisted stops after the listed ones.
///
/// ```toml
/// [console.layout]
/// "keyboard:Great" = { x = 0.42, y = 0.31 }
/// "jamb:Great" = { x = 0.02, y = 0.2, w = 0.14, h = 0.5 }
///
/// [console.order]
/// "Great" = ["Montre 8", "coupler:Swell to Great", "Bourdon 8"]
/// ```
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsoleDef {
    #[serde(default)]
    pub layout: BTreeMap<String, PanelPos>,
    #[serde(default)]
    pub order: BTreeMap<String, Vec<String>>,
    /// Whether engaged couplers pull the coupled keys down on the
    /// on-screen keyboards — the mechanical-action view. Absent means
    /// yes; display only, the sound never consults it.
    #[serde(default)]
    pub coupled_keys: Option<bool>,
    /// Per-coupler override of `coupled_keys`, by exact console name:
    /// `"never"` or `"always"`; unlisted couplers follow the default.
    #[serde(default)]
    pub coupler_keys: BTreeMap<String, String>,
}

/// The combination action's memory, as the organ file spells it.
///
/// Everything here is stored by **name**, the same text vocabulary the
/// bindings use: a registration made on this organ says something
/// honest about a renamed or rebuilt one, or nothing at all. A name
/// the loaded organ hasn't got is reported and skipped at recall — it
/// is never dropped from the file, because the stop it names may well
/// come back.
///
/// ```toml
/// [combinations]
/// divisional_intermanual_couplers = true
///
/// [[combinations.general]]
/// n = 1
/// stops = ["Montre 8", "Prestant 4"]
/// couplers = ["II/I"]
///
/// [[combinations.divisional]]
/// manual = "Grand-Orgue"
/// n = 1
/// stops = ["Montre 8"]
///
/// [[combinations.frame]]      # one step of the stepper/sequencer
/// n = 1
/// stops = ["Bourdon 8"]
///
/// [[combinations.crescendo]]  # one of the pedal's 32 stages
/// stage = 1
/// stops = ["Bourdon 8"]
/// ```
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombinationsDef {
    /// Overrides of the set's own `DivisionalsStore*` answers — a
    /// console fact the player may disagree with. Absent = whatever
    /// the sources said (see [`aristide_model::CombinationScope`]).
    #[serde(default)]
    pub divisional_intermanual_couplers: Option<bool>,
    #[serde(default)]
    pub divisional_intramanual_couplers: Option<bool>,
    #[serde(default)]
    pub divisional_tremulants: Option<bool>,
    #[serde(default, rename = "general")]
    pub generals: Vec<GeneralDef>,
    #[serde(default, rename = "divisional")]
    pub divisionals: Vec<DivisionalDef>,
    #[serde(default, rename = "frame")]
    pub frames: Vec<FrameDef>,
    #[serde(default, rename = "crescendo")]
    pub crescendo: Vec<CrescendoDef>,
}

impl CombinationsDef {
    /// The file's own answers laid over the sources' — each flag the
    /// file states wins, the rest stay as the sets defined them.
    pub fn apply_scope(&self, scope: &mut aristide_model::CombinationScope) {
        if let Some(on) = self.divisional_intermanual_couplers {
            scope.divisional_intermanual_couplers = on;
        }
        if let Some(on) = self.divisional_intramanual_couplers {
            scope.divisional_intramanual_couplers = on;
        }
        if let Some(on) = self.divisional_tremulants {
            scope.divisional_tremulants = on;
        }
    }
}

/// One general piston's stored registration, by slot number.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneralDef {
    pub n: u8,
    #[serde(default)]
    pub stops: Vec<String>,
    #[serde(default)]
    pub couplers: Vec<String>,
    #[serde(default)]
    pub tremulants: Vec<String>,
}

/// One divisional piston: a registration scoped to one manual.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DivisionalDef {
    pub manual: String,
    pub n: u8,
    #[serde(default)]
    pub stops: Vec<String>,
    #[serde(default)]
    pub couplers: Vec<String>,
    #[serde(default)]
    pub tremulants: Vec<String>,
}

/// One frame of the stepper: a general-shaped registration at a
/// position in the sequence. `n` is 1-based and decides the order, so
/// the file can be hand-reordered without moving whole blocks.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameDef {
    pub n: u16,
    #[serde(default)]
    pub stops: Vec<String>,
    #[serde(default)]
    pub couplers: Vec<String>,
    #[serde(default)]
    pub tremulants: Vec<String>,
}

/// One stage of the crescendo pedal: the stops it *adds*. Stage 1 is
/// the pedal's first click off the heel; the pedal sounds the union of
/// every stage up to where it stands.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrescendoDef {
    pub stage: u8,
    #[serde(default)]
    pub stops: Vec<String>,
}

/// One panel's top-left corner — and, once resized, its size — as
/// fractions of the console canvas (0..1 on each axis). Size absent
/// means the panel hugs its content, as it always has.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelPos {
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub w: Option<f32>,
    #[serde(default)]
    pub h: Option<f32>,
}

impl Definition {
    /// Everything downstream of loading treats a composite exactly
    /// like a set + sidecar; this is that sidecar.
    pub fn to_sidecar(&self) -> Sidecar {
        Sidecar {
            // A composite is named by its own `name`, not a sidecar
            // override.
            name: String::new(),
            midi: sidecar::Midi {
                channels: self.midi.channels.clone(),
            },
            registration: self.registration.clone(),
            wind: self.wind.clone(),
            tremulant: self.tremulant.clone(),
            samples: self.samples.clone(),
            tuning: self.tuning.clone(),
            reverb: self.reverb.clone(),
            noises: self.noises.clone(),
            sample_end_fade: self.sample_end_fade,
            enclosures: self.enclosures.clone(),
            couplers: self.couplers.clone(),
            routing: self.routing.clone(),
            voicing: self.voicing.clone(),
            rules: self.rules.clone(),
        }
    }

    /// Whether this file declares any shape of its own. A file that
    /// doesn't takes every source whole; one that does gets exactly
    /// what it pulls.
    fn declares(&self) -> bool {
        !self.manuals.is_empty()
            || !self.divisions.is_empty()
            || !self.stops.is_empty()
            || !self.blanks.is_empty()
    }

    /// Aliases a pull actually names; a file declaring nothing takes
    /// every source whole, so all of them. A `layout = true` source is
    /// used by definition — its chests and boxes shape the instrument
    /// even before anything is pulled from it.
    fn used_sources(&self) -> HashSet<&str> {
        if !self.declares() {
            self.sources.keys().map(String::as_str).collect()
        } else {
            self.divisions
                .iter()
                .map(|d| d.from.as_str())
                .chain(self.stops.iter().map(|s| s.from.as_str()))
                .chain(
                    self.sources
                        .iter()
                        .filter(|(_, source)| source.layout())
                        .map(|(alias, _)| alias.as_str()),
                )
                .collect()
        }
    }
}

/// One declared manual's own tuning, no further parsed than names —
/// resolving temperaments and reading scale files is the server's
/// business. Each `None` means "follow the instrument-wide `[tuning]`".
#[derive(Debug, Clone, PartialEq)]
pub struct ManualTuningDef {
    pub manual: usize,
    pub temperament: Option<String>,
    /// Divisions per octave of its own (see `[tuning] edo`).
    pub edo: Option<u16>,
    pub reference_key: Option<KeySpec>,
    pub reference_hz: Option<f64>,
    pub transpose: Option<i8>,
    pub scale: Option<String>,
    pub keymap: Option<String>,
    pub pipes: Option<String>,
    pub temperament_root: Option<String>,
    pub offsets: Option<[f32; 12]>,
    pub offset_cents: Option<f64>,
    pub period: Option<f64>,
    pub steps: Option<Vec<f64>>,
    pub start_key: Option<KeySpec>,
}

/// Where an assembled stop came from — the coordinates every per-stop
/// file edit (rename, re-source, delete) needs to find its line again.
#[derive(Debug, Clone, PartialEq)]
pub struct StopProvenance {
    /// The `[sources]` alias (for an implicit combination, the label).
    pub source: String,
    /// The source's own manual the stop sat on.
    pub source_manual: String,
    /// The source's own name for the stop, before any rename.
    pub source_stop: String,
    /// Whether a `[[division]]` pull brought it in (true) or a
    /// `[[stop]]` line of its own (false).
    pub via_division: bool,
    /// A `[[blank]]` line of the file's own rather than a pull: `source`
    /// is empty and `source_stop` is the name it was loaded under.
    pub blank: bool,
}

#[derive(Debug)]
pub struct Assembled {
    pub organ: Organ,
    /// The composite's instrument-wide settings, in sidecar form.
    pub sidecar: Sidecar,
    pub midi: MidiDef,
    /// (source index, source stop id) → the assembled stop, so
    /// decisions made against a source's own names (a sidecar's
    /// default registration) can ride across the assembly.
    pub stop_map: HashMap<(usize, StopId), StopId>,
    /// Every whole-division pull that happened: (source index, source
    /// manual name, assembled manual index). This is the composite's
    /// structure in saveable form — a definition file that replays
    /// these pulls rebuilds the same instrument.
    pub division_pulls: Vec<(usize, String, usize)>,
    /// Per assembled stop, indexed like `organ.stops` (`StopId` order):
    /// where it came from.
    pub provenance: Vec<StopProvenance>,
    /// Per assembled stop: its declared knob engraving (the footage
    /// line), if the pull gave it one. `""` engraves nothing.
    pub pitch_labels: Vec<Option<String>>,
    /// Declared manuals that carry a tuning of their own. Parsing the
    /// temperament is the server's business — the format stays a name.
    pub manual_tuning: Vec<ManualTuningDef>,
    /// Sources that carry a tuning of their own, by alias — same
    /// contract, names not yet parsed.
    pub source_tuning: BTreeMap<String, sidecar::TuningOverride>,
    /// Per assembled rank, indexed like `organ.ranks`: the alias of
    /// the source it was pulled from — a rank comes from exactly one
    /// set, which is what lets a set be tuned as a set.
    pub rank_sources: Vec<String>,
    /// The file's `[console.layout]`, verbatim — cosmetic console-canvas
    /// positions, meaningful only when this definition is the organ's
    /// own file (never merged from a source, unlike everything else
    /// here).
    pub console_layout: BTreeMap<String, PanelPos>,
    /// The file's `[console.order]`, verbatim — each division's
    /// drawknob order by console stop name (couplers homed in a jamb
    /// ride along as `coupler:<name>` entries), same cosmetic contract.
    pub console_order: BTreeMap<String, Vec<String>>,
    /// The file's `[console] coupled_keys` — whether engaged couplers
    /// pull the coupled keys down on screen. Absent means yes.
    pub console_coupled_keys: Option<bool>,
    /// The file's `[console.coupler_keys]` — per-coupler `"never"` /
    /// `"always"` overrides of `coupled_keys`, by console name.
    pub console_coupler_keys: BTreeMap<String, String>,
    /// The file's `[combinations]` — every stored registration, by
    /// name, exactly as written.
    pub combinations: CombinationsDef,
    /// The file's top-level `adopted` flag — see `Definition::adopted`.
    pub adopted: bool,
    pub warnings: Vec<String>,
}

/// Whether a set path names a composite definition rather than a
/// sample-set format.
pub fn is_definition(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
}

/// Load a composite organ: parse the file, load the sources it uses,
/// assemble the instrument.
pub fn load(path: &Path) -> Result<Assembled, InstrumentError> {
    let text = std::fs::read_to_string(path)?;
    let def: Definition = toml::from_str(&text)?;
    if def.name.trim().is_empty() {
        return Err(invalid("the organ needs a name"));
    }
    let dir = path.parent().unwrap_or(Path::new(""));
    let used = def.used_sources();
    let mut sources = Vec::new();
    let mut warnings = Vec::new();
    for (alias, source) in &def.sources {
        if !used.contains(alias.as_str()) {
            warnings.push(format!("source {alias:?} is never used — not loaded"));
            continue;
        }
        let source_path = source.path();
        let resolved = if source_path.is_absolute() {
            source_path.to_path_buf()
        } else {
            dir.join(source_path)
        };
        let loaded =
            crate::load_set(&resolved).map_err(|e| InstrumentError::Source {
                alias: alias.clone(),
                path: resolved.clone(),
                message: e.to_string(),
            })?;
        warnings.extend(loaded.warnings.iter().map(|w| format!("{alias}: {w}")));
        sources.push((alias.clone(), loaded.organ));
    }
    assemble(&def, &sources, warnings)
}

/// The per-stop knobs a pull may set on top of what the source stop
/// declares: a console rename, a drawknob engraving, pipe sharing.
#[derive(Default)]
struct StopOverrides {
    rename: Option<String>,
    pitch_label: Option<String>,
    own_pipes: Option<bool>,
    compass: Option<String>,
}

/// A [[division]] pull's per-stop override maps, keyed by source stop
/// name.
struct DivisionOverrides<'a> {
    rename: &'a BTreeMap<String, String>,
    pitch_label: &'a BTreeMap<String, String>,
    own_pipes: &'a BTreeMap<String, bool>,
    compass: &'a BTreeMap<String, String>,
}

/// A stop placed but not yet fixed to a compass: its ranges anchor to
/// absolute MIDI notes (what the source keys meant), and only once
/// every manual's compass is settled do they become key indices again.
struct PlacedStop {
    name: String,
    manual: usize,
    ranges: Vec<PlacedRange>,
    own_pipes: bool,
    compass: Option<(i32, i32)>,
}

struct PlacedRange {
    rank: RankId,
    first_midi: i32,
    key_count: i32,
    first_pipe: i32,
}

struct Assembly<'a> {
    sources: &'a [(String, Organ)],
    stop_map: HashMap<(usize, StopId), StopId>,
    division_pulls: Vec<(usize, String, usize)>,
    manuals: Vec<Manual>,
    /// Per manual: the file-declared compass, if any.
    declared: Vec<Option<(u8, u8)>>,
    /// Per manual: the declared hex layout, settled in `finish` once
    /// the compass is known.
    hex_defs: Vec<Option<HexDef>>,
    placed: Vec<PlacedStop>,
    /// Parallel to `placed`: where each stop came from.
    provenance: Vec<StopProvenance>,
    /// Parallel to `placed`: declared knob engravings.
    pitch_labels: Vec<Option<String>>,
    ranks: Vec<Rank>,
    windchests: Vec<Windchest>,
    enclosures: Vec<Enclosure>,
    tremulants: Vec<aristide_model::Tremulant>,
    /// Source manuals pulled as whole divisions, per source: the only
    /// pulls that carry the source's own couplers with them.
    division_map: Vec<HashMap<ManualId, usize>>,
    rank_map: HashMap<(usize, RankId), RankId>,
    chest_map: HashMap<(usize, u32), u32>,
    enclosure_map: HashMap<(usize, u32), u32>,
    tremulant_map: HashMap<(usize, u32), u32>,
    warnings: Vec<String>,
}

/// Assemble a composite from already-loaded sources. `load` is this
/// after parsing and source loading; the server also calls it directly
/// to make a multi-set launch an implicit composite (a [`Definition`]
/// with sources and no pulls — everything, as the sources define it).
/// Assemble a composite from already-loaded sources. `load` is this
/// after parsing and source loading; the server also calls it directly
/// to make a multi-set launch an implicit composite (a [`Definition`]
/// with sources and no pulls — everything, as the sources define it).
pub fn assemble(
    def: &Definition,
    sources: &[(String, Organ)],
    warnings: Vec<String>,
) -> Result<Assembled, InstrumentError> {
    let mut assembly = Assembly {
        sources,
        stop_map: HashMap::new(),
        division_pulls: Vec::new(),
        manuals: Vec::new(),
        declared: Vec::new(),
        hex_defs: Vec::new(),
        placed: Vec::new(),
        provenance: Vec::new(),
        pitch_labels: Vec::new(),
        ranks: Vec::new(),
        windchests: Vec::new(),
        enclosures: Vec::new(),
        tremulants: Vec::new(),
        division_map: vec![HashMap::new(); sources.len()],
        rank_map: HashMap::new(),
        chest_map: HashMap::new(),
        enclosure_map: HashMap::new(),
        tremulant_map: HashMap::new(),
        warnings,
    };
    create_manuals(&mut assembly, def)?;
    if !def.declares() {
        pull_implicit_sources(&mut assembly, sources)?;
    } else {
        register_layout_sources(&mut assembly, def, sources);
        pull_declared_divisions(&mut assembly, def, sources)?;
        pull_declared_stops(&mut assembly, def, sources)?;
        place_blank_stops(&mut assembly, def)?;
    }
    apply_moves(&mut assembly, def);

    let manual_tuning = manual_tuning_defs(def);
    let source_tuning = source_tuning_defs(def);
    let (mut organ, rank_sources) = finish_assembly(&mut assembly, def);
    // How far divisionals reach is a console fact of the *set*: the
    // first source that states one supplies it (a composite of several
    // sets has one combination action, not one per set), and the
    // file's own `[combinations]` flags override that.
    organ.combinations = sources
        .iter()
        .map(|(_, source)| source.combinations)
        .find(|scope| *scope != aristide_model::CombinationScope::default())
        .unwrap_or_default();
    def.combinations.apply_scope(&mut organ.combinations);

    Ok(Assembled {
        organ,
        sidecar: def.to_sidecar(),
        midi: def.midi.clone(),
        stop_map: assembly.stop_map,
        division_pulls: assembly.division_pulls,
        provenance: assembly.provenance,
        pitch_labels: assembly.pitch_labels,
        manual_tuning,
        source_tuning,
        rank_sources,
        console_layout: def.console.layout.clone(),
        console_order: def.console.order.clone(),
        console_coupled_keys: def.console.coupled_keys,
        console_coupler_keys: def.console.coupler_keys.clone(),
        combinations: def.combinations.clone(),
        adopted: def.adopted,
        warnings: assembly.warnings,
    })
}

/// Every `[[blank]]`: a stop with no ranks, silent until its rule
/// sounds other stops' pipes.
fn place_blank_stops(assembly: &mut Assembly, def: &Definition) -> Result<(), InstrumentError> {
    for blank in &def.blanks {
        let manual = assembly.find_manual(&blank.on)?;
        assembly.pitch_labels.push(None);
        assembly.provenance.push(StopProvenance {
            source: String::new(),
            source_manual: blank.on.clone(),
            source_stop: blank.name.clone(),
            via_division: false,
            blank: true,
        });
        assembly.placed.push(PlacedStop {
            name: blank.name.clone(),
            manual,
            ranges: Vec::new(),
            own_pipes: false,
            compass: None,
        });
    }
    Ok(())
}

/// Every file-declared `[[manual]]`, created out of thin air before any
/// pull touches them.
fn create_manuals(assembly: &mut Assembly, def: &Definition) -> Result<(), InstrumentError> {
    for manual in &def.manuals {
        let compass = declared_compass(manual)?;
        let kind = match manual.kind.as_deref() {
            None => ManualKind::Manual,
            Some(text) => ManualKind::parse(text).unwrap_or_else(|| {
                assembly.warnings.push(format!(
                    "manual {:?}: unknown kind {text:?} — treating it as a hand keyboard \
                     (kinds: manual, pedal, microtonal)",
                    manual.name
                ));
                ManualKind::Manual
            }),
        };
        assembly.create_manual(manual.name.clone(), compass, kind, manual.hex.clone());
    }
    Ok(())
}

/// Nothing declared: every source contributes everything — wrapping a
/// set as an organ is just naming it as a source. Wind and boxes
/// register up front in the source's own order, so a wrapped set keeps
/// its numbering exactly (its sidecar's `[tremulant] chests` still mean
/// the same chests); selective pulls instead carry only what their
/// pipes touch.
fn pull_implicit_sources(
    assembly: &mut Assembly,
    sources: &[(String, Organ)],
) -> Result<(), InstrumentError> {
    for (source_idx, (_, organ)) in sources.iter().enumerate() {
        for enclosure in 0..organ.enclosures.len() as u32 {
            assembly.enclosure_index(source_idx, enclosure);
        }
        for tremulant in 0..organ.tremulants.len() as u32 {
            assembly.tremulant_index(source_idx, tremulant);
        }
        let mut numbers: Vec<u32> = organ.windchests.iter().map(|c| c.number).collect();
        numbers.sort_unstable();
        for number in numbers {
            assembly.chest_number(source_idx, number);
        }
        let none = DivisionOverrides {
            rename: &BTreeMap::new(),
            pitch_label: &BTreeMap::new(),
            own_pipes: &BTreeMap::new(),
            compass: &BTreeMap::new(),
        };
        for manual_idx in 0..organ.manuals.len() {
            assembly.pull_division(source_idx, manual_idx, None, &[], &none)?;
        }
    }
    Ok(())
}

/// Layout sources first: their chests and boxes register whole, in the
/// source's own order, before any pull touches them — the same
/// up-front pass the implicit branch does, so numbering survives
/// selective pulls.
fn register_layout_sources(assembly: &mut Assembly, def: &Definition, sources: &[(String, Organ)]) {
    for (alias, source) in &def.sources {
        if !source.layout() {
            continue;
        }
        let Ok(source_idx) = assembly.source(alias) else {
            continue; // not loaded (unreadable earlier, already reported)
        };
        let organ = &sources[source_idx].1;
        for enclosure in 0..organ.enclosures.len() as u32 {
            assembly.enclosure_index(source_idx, enclosure);
        }
        for tremulant in 0..organ.tremulants.len() as u32 {
            assembly.tremulant_index(source_idx, tremulant);
        }
        let mut numbers: Vec<u32> = organ.windchests.iter().map(|c| c.number).collect();
        numbers.sort_unstable();
        for number in numbers {
            assembly.chest_number(source_idx, number);
        }
    }
}

/// Every `[[division]]` pull, in file order.
fn pull_declared_divisions(
    assembly: &mut Assembly,
    def: &Definition,
    sources: &[(String, Organ)],
) -> Result<(), InstrumentError> {
    for pull in &def.divisions {
        let source_idx = assembly.source(&pull.from)?;
        let organ = &sources[source_idx].1;
        let names: Vec<&str> = organ.manuals.iter().map(|m| m.name.as_str()).collect();
        let matches = sidecar::match_names(&names, &pull.manual);
        if matches.is_empty() {
            assembly.warnings.push(format!(
                "division {:?}: {:?} has no such manual — skipped",
                pull.manual, pull.from
            ));
        }
        for manual_idx in matches {
            // Same healing as [[move]] and [[stop]] below: an `on`
            // naming a manual this organ no longer declares (a
            // console gesture that raced a rename's rebuild, a
            // manual since removed) skips with a warning — it must
            // never brick the organ file.
            if let Err(err) = assembly.pull_division(
                source_idx,
                manual_idx,
                pull.on.as_deref(),
                &pull.except,
                &DivisionOverrides {
                    rename: &pull.rename,
                    pitch_label: &pull.pitch_label,
                    own_pipes: &pull.own_pipes,
                    compass: &pull.compass,
                },
            ) {
                assembly.warnings.push(format!(
                    "division {:?} from {:?}: {err} — skipped",
                    pull.manual, pull.from
                ));
            }
        }
    }
    Ok(())
}

/// Every `[[stop]]` pull, in file order.
fn pull_declared_stops(
    assembly: &mut Assembly,
    def: &Definition,
    sources: &[(String, Organ)],
) -> Result<(), InstrumentError> {
    for pull in &def.stops {
        let source_idx = assembly.source(&pull.from)?;
        let organ = &sources[source_idx].1;
        // A `manual` filter narrows the candidates to one source
        // division's stops before the name pattern runs.
        let candidates: Vec<usize> = match &pull.manual {
            Some(pattern) => {
                let manual_names: Vec<&str> =
                    organ.manuals.iter().map(|m| m.name.as_str()).collect();
                let manuals: HashSet<ManualId> = sidecar::match_names(&manual_names, pattern)
                    .into_iter()
                    .map(|index| organ.manuals[index].id)
                    .collect();
                if manuals.is_empty() {
                    assembly.warnings.push(format!(
                        "stop {:?}: {:?} has no manual {pattern:?} — skipped",
                        pull.stop, pull.from
                    ));
                    continue;
                }
                organ
                    .stops
                    .iter()
                    .enumerate()
                    .filter(|(_, stop)| manuals.contains(&stop.manual))
                    .map(|(index, _)| index)
                    .collect()
            }
            None => (0..organ.stops.len()).collect(),
        };
        let names: Vec<&str> = candidates
            .iter()
            .map(|&index| organ.stops[index].name.as_str())
            .collect();
        let matches: Vec<usize> = sidecar::match_names(&names, &pull.stop)
            .into_iter()
            .map(|at| candidates[at])
            .collect();
        if matches.is_empty() {
            assembly.warnings.push(format!(
                "stop {:?}: {:?} has no such stop — skipped",
                pull.stop, pull.from
            ));
            continue;
        }
        let rename = match (matches.len(), &pull.rename) {
            (1, rename) => rename.clone(),
            (_, Some(rename)) => {
                assembly.warnings.push(format!(
                    "stop {:?} matched {} stops — rename {rename:?} not applied",
                    pull.stop,
                    matches.len()
                ));
                None
            }
            _ => None,
        };
        let pitch_label = match (matches.len(), &pull.pitch_label) {
            (1, label) => label.clone(),
            _ => None,
        };
        // An `on` naming a manual this organ no longer declares is
        // dropped with a warning, not a load failure — the same
        // healing [[move]] got when a raced rename bricked a file
        // in the field (2026-08-21); a [[stop]] line proved able to
        // do the very same thing.
        let target = match assembly.find_manual(&pull.on) {
            Ok(target) => target,
            Err(err) => {
                assembly
                    .warnings
                    .push(format!("stop {:?}: {err} — skipped", pull.stop));
                continue;
            }
        };
        for stop_idx in matches {
            assembly.place_stop(
                source_idx,
                stop_idx,
                target,
                StopOverrides {
                    rename: rename.clone(),
                    pitch_label: pitch_label.clone(),
                    own_pipes: pull.own_pipes,
                    compass: pull.compass.clone(),
                },
                false,
            );
        }
    }
    Ok(())
}

/// Moves come last: whatever the pulls assembled, a [[move]] entry
/// relocates by name — ranges stay pitch-anchored until `finish`, so
/// re-anchoring onto the new manual is automatic.
fn apply_moves(assembly: &mut Assembly, def: &Definition) {
    for wanted in &def.moves {
        // A move that no longer resolves is dropped with a warning, not
        // a load failure — same treatment as its stop going missing
        // below. A stale one (a console gesture that raced a rename's
        // rebuild, a manual since removed) must never brick the organ.
        let (from, to) = match (
            assembly.find_manual(&wanted.from),
            assembly.find_manual(&wanted.to),
        ) {
            (Ok(from), Ok(to)) => (from, to),
            (Err(err), _) | (_, Err(err)) => {
                assembly
                    .warnings
                    .push(format!("move: {:?}: {err} — skipped", wanted.stop));
                continue;
            }
        };
        let on_from: Vec<usize> = assembly
            .placed
            .iter()
            .enumerate()
            .filter(|(_, stop)| stop.manual == from)
            .map(|(index, _)| index)
            .collect();
        let names: Vec<&str> = on_from
            .iter()
            .map(|&index| assembly.placed[index].name.as_str())
            .collect();
        let matches = sidecar::match_names(&names, &wanted.stop);
        if matches.is_empty() {
            assembly.warnings.push(format!(
                "move: no stop {:?} on {:?} — skipped",
                wanted.stop, wanted.from
            ));
        }
        for at in matches {
            assembly.placed[on_from[at]].manual = to;
        }
    }
}

/// Declared manuals that carry a tuning of their own, in the format
/// the server parses.
fn manual_tuning_defs(def: &Definition) -> Vec<ManualTuningDef> {
    def.manuals
        .iter()
        .enumerate()
        .filter(|(_, manual)| {
            manual.temperament.is_some()
                || manual.edo.is_some()
                || manual.reference_key.is_some()
                || manual.reference_hz.is_some()
                || manual.transpose.is_some()
                || manual.scale.is_some()
                || manual.pipes.is_some()
                || manual.temperament_root.is_some()
                || manual.offsets.is_some()
                || manual.offset_cents.is_some()
                || manual.period.is_some()
                || manual.steps.is_some()
                || manual.start_key.is_some()
        })
        .map(|(index, manual)| ManualTuningDef {
            manual: index,
            temperament: manual.temperament.clone(),
            edo: manual.edo,
            reference_key: manual.reference_key.clone(),
            reference_hz: manual.reference_hz,
            transpose: manual.transpose,
            scale: manual.scale.clone(),
            keymap: manual.keymap.clone(),
            pipes: manual.pipes.clone(),
            temperament_root: manual.temperament_root.clone(),
            offsets: manual.offsets,
            offset_cents: manual.offset_cents,
            period: manual.period,
            steps: manual.steps.clone(),
            start_key: manual.start_key.clone(),
        })
        .collect()
}

/// Sources that carry a tuning of their own, by alias.
fn source_tuning_defs(def: &Definition) -> BTreeMap<String, sidecar::TuningOverride> {
    def.sources
        .iter()
        .filter_map(|(alias, source)| Some((alias.clone(), source.tuning()?.clone())))
        .collect()
}

/// Settle the assembly into an [`Organ`] and work out which source
/// alias each assembled rank came from.
fn finish_assembly(assembly: &mut Assembly, def: &Definition) -> (Organ, Vec<String>) {
    let mut organ = assembly.finish(def.name.clone());
    apply_enclosure_defs(&mut organ, &def.enclosure_defs, &mut assembly.warnings);
    let mut rank_sources = vec![String::new(); organ.ranks.len()];
    for (&(source, _), &rank) in &assembly.rank_map {
        if let (Some(slot), Some((alias, _))) =
            (rank_sources.get_mut(rank.0 as usize), assembly.sources.get(source))
        {
            *slot = alias.clone();
        }
    }
    (organ, rank_sources)
}

/// How closed a defined box can get, as GO expresses it: a linear
/// amplitude percentage. ~25% is ≈ −12 dB broadband before the
/// engine's extra treble shelf — a realistic wooden box. The
/// instrument-wide `[enclosures] floor_db` overrides it as usual.
const DEFINED_BOX_FLOOR_PERCENT: f64 = 25.0;

/// Realize `[[enclosure]]` definitions on the assembled organ: each
/// becomes a model enclosure whose member ranks' windchests list it,
/// splitting any chest shared with non-members. An empty box is kept —
/// the console's editor creates a box first and drags stops in after.
fn apply_enclosure_defs(organ: &mut Organ, defs: &[EnclosureDef], warnings: &mut Vec<String>) {
    for def in defs {
        let mut members: HashSet<usize> = HashSet::new();
        {
            let stop_names: Vec<&str> = organ.stops.iter().map(|s| s.name.as_str()).collect();
            for pattern in &def.stops {
                let matches = sidecar::match_names(&stop_names, pattern);
                if matches.is_empty() {
                    warnings.push(format!(
                        "enclosure {:?}: no stop matches {pattern:?}",
                        def.name
                    ));
                }
                members.extend(matches);
            }
            let manual_names: Vec<&str> = organ.manuals.iter().map(|m| m.name.as_str()).collect();
            for pattern in &def.manuals {
                let matches = sidecar::match_names(&manual_names, pattern);
                if matches.is_empty() {
                    warnings.push(format!(
                        "enclosure {:?}: no manual matches {pattern:?}",
                        def.name
                    ));
                }
                let manuals: HashSet<ManualId> =
                    matches.into_iter().map(|index| organ.manuals[index].id).collect();
                members.extend(
                    organ
                        .stops
                        .iter()
                        .enumerate()
                        .filter(|(_, stop)| manuals.contains(&stop.manual))
                        .map(|(index, _)| index),
                );
            }
        }
        let member_ranks: HashSet<RankId> = members
            .iter()
            .flat_map(|&index| organ.stops[index].ranks.iter().map(|range| range.rank))
            .collect();
        let enclosure_index = organ.enclosures.len() as u32;
        organ.enclosures.push(Enclosure {
            name: def.name.clone(),
            amp_minimum_level: DEFINED_BOX_FLOOR_PERCENT,
            midi_input_number: None,
            displayed: true,
        });

        let mut next_chest = organ.windchests.iter().map(|c| c.number).max().unwrap_or(0);
        let member_chests: HashSet<u32> = organ
            .ranks
            .iter()
            .filter(|rank| member_ranks.contains(&rank.id))
            .map(|rank| rank.windchest)
            .collect();
        for chest in member_chests {
            let shared = organ
                .ranks
                .iter()
                .any(|rank| rank.windchest == chest && !member_ranks.contains(&rank.id));
            let existing = organ.windchests.iter_mut().find(|c| c.number == chest);
            match existing {
                Some(existing) if !shared => {
                    if !existing.enclosures.contains(&enclosure_index) {
                        existing.enclosures.push(enclosure_index);
                    }
                }
                _ => {
                    // Shared (or chest 0, the "no chest" marker): the
                    // box's own pipes move onto a chest of their own,
                    // carrying whatever boxes the old chest was in.
                    let mut own = organ
                        .windchests
                        .iter()
                        .find(|c| c.number == chest)
                        .cloned()
                        .unwrap_or(Windchest {
                            number: chest,
                            name: String::new(),
                            enclosures: Vec::new(),
                            tremulants: Vec::new(),
                        });
                    next_chest += 1;
                    own.number = next_chest;
                    own.name = if own.name.is_empty() {
                        def.name.clone()
                    } else {
                        format!("{} — {}", own.name, def.name)
                    };
                    own.enclosures.push(enclosure_index);
                    organ.windchests.push(own);
                    for rank in &mut organ.ranks {
                        if rank.windchest == chest && member_ranks.contains(&rank.id) {
                            rank.windchest = next_chest;
                        }
                    }
                }
            }
        }
    }
}

fn declared_compass(manual: &ManualDef) -> Result<Option<(u8, u8)>, InstrumentError> {
    let note = |spec: &KeySpec, end: &str| {
        spec.midi_note().ok_or_else(|| {
            invalid(format!("manual {:?}: {end} is not a key", manual.name))
        })
    };
    match (&manual.low, &manual.high) {
        (Some(low), Some(high)) => {
            let (low, high) = (note(low, "low")?, note(high, "high")?);
            if low > high {
                return Err(invalid(format!(
                    "manual {:?}: low is above high",
                    manual.name
                )));
            }
            Ok(Some((low, high)))
        }
        (None, None) => Ok(None),
        _ => Err(invalid(format!(
            "manual {:?}: give both low and high, or neither",
            manual.name
        ))),
    }
}

/// Settle a declared hex layout against its manual's settled compass:
/// absent fields follow [`HexLayout::default_for`], out-of-range
/// dimensions clamp with a warning — a wild number must not brick the
/// organ. Columns left undeclared are fitted to the compass under
/// whatever step-vectors were chosen.
fn resolve_hex(
    def: &HexDef,
    manual: &str,
    first_key: u16,
    key_count: u16,
    warnings: &mut Vec<String>,
) -> HexLayout {
    let mut layout = HexLayout::default_for(first_key, key_count);
    let clamped = |what: &str, value: i64, max: i64, warnings: &mut Vec<String>| {
        let kept = value.clamp(1, max);
        if kept != value {
            warnings.push(format!(
                "manual {manual:?}: hex {what} {value} is outside 1..{max} — using {kept}"
            ));
        }
        kept as u8
    };
    if let Some(right) = def.right {
        layout.right = right;
    }
    if let Some(upright) = def.upright {
        layout.upright = upright;
    }
    if let Some(anchor) = &def.anchor {
        let note = match anchor {
            // Numbers pass through u16-wide: a widened manual's keys
            // run past MIDI's 127 and the anchor may follow.
            KeySpec::Number(n) => u16::try_from(*n).ok(),
            KeySpec::Name(name) => sidecar::parse_note_name(name).map(u16::from),
        };
        match note {
            Some(note) => layout.anchor = note,
            None => warnings.push(format!(
                "manual {manual:?}: hex anchor {anchor:?} is not a key — \
                 using the compass bottom"
            )),
        }
    }
    if let Some(rows) = def.rows {
        layout.rows = clamped("rows", rows as i64, HexLayout::MAX_ROWS as i64, warnings);
    }
    match def.cols {
        Some(cols) => {
            layout.cols = clamped("cols", cols as i64, HexLayout::MAX_COLS as i64, warnings);
        }
        None => {
            layout.cols = 1;
            layout.fit_cols(first_key as i32 + key_count.max(1) as i32 - 1);
        }
    }
    layout
}

impl Assembly<'_> {
    fn source(&self, alias: &str) -> Result<usize, InstrumentError> {
        self.sources
            .iter()
            .position(|(name, _)| name == alias)
            .ok_or_else(|| invalid(format!("{alias:?} is not a [sources] alias")))
    }

    fn create_manual(
        &mut self,
        name: String,
        declared: Option<(u8, u8)>,
        kind: ManualKind,
        hex: Option<HexDef>,
    ) -> usize {
        let index = self.manuals.len();
        self.manuals.push(Manual {
            id: ManualId(index as u32),
            name,
            // Placeholders; `finish` settles every compass at once.
            first_midi_note: 36,
            key_count: 61,
            kind,
            hex: None, // settled with the compass, from `hex_defs`
        });
        self.declared.push(declared);
        self.hex_defs.push(hex);
        index
    }

    /// The composite manual a name means. Creation is never implicit
    /// here: a typo must fail loudly, not conjure a silent manual.
    fn find_manual(&self, pattern: &str) -> Result<usize, InstrumentError> {
        let names: Vec<&str> = self.manuals.iter().map(|m| m.name.as_str()).collect();
        match sidecar::match_names(&names, pattern).as_slice() {
            [index] => Ok(*index),
            [] => Err(invalid(format!(
                "{pattern:?} names no manual of this organ — declare it with [[manual]]"
            ))),
            _ => Err(invalid(format!("{pattern:?} is ambiguous between manuals"))),
        }
    }

    fn pull_division(
        &mut self,
        source_idx: usize,
        manual_idx: usize,
        on: Option<&str>,
        except: &[String],
        overrides: &DivisionOverrides,
    ) -> Result<(), InstrumentError> {
        let (alias, organ) = &self.sources[source_idx];
        let source_manual = organ.manuals[manual_idx].clone();
        let target = match on {
            Some(name) => self.find_manual(name)?,
            None => {
                // A created manual keeps the source's name (suffixed
                // only on collision) and its exact compass.
                let collides = self
                    .manuals
                    .iter()
                    .any(|m| m.name.eq_ignore_ascii_case(&source_manual.name));
                let name = if collides {
                    format!("{} — {alias}", source_manual.name)
                } else {
                    source_manual.name.clone()
                };
                let low = source_manual.first_midi_note;
                let high =
                    (low as i32 + source_manual.key_count as i32 - 1).clamp(0, 127) as u8;
                self.create_manual(
                    name,
                    Some((low, high)),
                    source_manual.kind,
                    source_manual.hex.map(HexDef::from_layout),
                )
            }
        };
        self.division_map[source_idx].insert(source_manual.id, target);
        self.division_pulls
            .push((source_idx, source_manual.name.clone(), target));
        let stops: Vec<usize> = organ
            .stops
            .iter()
            .enumerate()
            .filter(|(_, stop)| stop.manual == source_manual.id)
            .map(|(index, _)| index)
            .collect();
        // `except` leaves stops behind; a pattern matching nothing is a
        // stale line (the stop was renamed at the source, say) and must
        // warn, never brick.
        let names: Vec<&str> = stops
            .iter()
            .map(|&index| organ.stops[index].name.as_str())
            .collect();
        let mut left_behind = HashSet::new();
        for pattern in except {
            let matched = sidecar::match_names(&names, pattern);
            if matched.is_empty() {
                self.warnings.push(format!(
                    "division {:?} from {:?}: except {pattern:?} matches nothing",
                    source_manual.name, alias
                ));
            }
            left_behind.extend(matched);
        }
        for (unmatched, _) in overrides.rename.iter().filter(|(from, _)| {
            !names
                .iter()
                .enumerate()
                .any(|(at, name)| *name == from.as_str() && !left_behind.contains(&at))
        }) {
            self.warnings.push(format!(
                "division {:?} from {:?}: rename {unmatched:?} names no pulled stop",
                source_manual.name, alias
            ));
        }
        for (at, stop_idx) in stops.into_iter().enumerate() {
            if left_behind.contains(&at) {
                continue;
            }
            let name = &organ.stops[stop_idx].name;
            let overrides = StopOverrides {
                rename: overrides.rename.get(name).cloned(),
                pitch_label: overrides.pitch_label.get(name).cloned(),
                own_pipes: overrides.own_pipes.get(name).copied(),
                compass: overrides.compass.get(name).cloned(),
            };
            self.place_stop(source_idx, stop_idx, target, overrides, true);
        }
        Ok(())
    }

    fn place_stop(
        &mut self,
        source_idx: usize,
        stop_idx: usize,
        target: usize,
        overrides: StopOverrides,
        via_division: bool,
    ) {
        let organ = &self.sources[source_idx].1;
        let stop = &organ.stops[stop_idx];
        self.pitch_labels.push(overrides.pitch_label);
        self.provenance.push(StopProvenance {
            source: self.sources[source_idx].0.clone(),
            source_manual: organ
                .manuals
                .iter()
                .find(|m| m.id == stop.manual)
                .map(|m| m.name.clone())
                .unwrap_or_default(),
            source_stop: stop.name.clone(),
            via_division,
            blank: false,
        });
        self.stop_map
            .insert((source_idx, stop.id), StopId(self.placed.len() as u32));
        // Anchoring is by pitch position, not key index: the key that
        // meant tenor C on the source manual means tenor C wherever
        // the stop lands.
        let first_midi = organ
            .manuals
            .iter()
            .find(|m| m.id == stop.manual)
            .map(|m| m.first_midi_note as i32)
            .unwrap_or_else(|| {
                self.warnings.push(format!(
                    "stop {:?} sits on a manual its own set hasn't got — anchored at 36",
                    stop.name
                ));
                36
            });
        let name = overrides.rename.unwrap_or_else(|| stop.name.clone());
        let ranges = stop
            .ranks
            .clone()
            .iter()
            .map(|range| PlacedRange {
                rank: self.pull_rank(source_idx, range.rank),
                first_midi: first_midi + range.first_key as i32,
                key_count: range.key_count as i32,
                first_pipe: range.first_pipe as i32,
            })
            .collect();
        let compass = match overrides.compass.as_deref() {
            None => stop.compass,
            Some(text) => match crate::sidecar::parse_key_span(text) {
                Some(span) if span.0 >= 0 && span.1 <= 127 => Some(span),
                _ => {
                    self.warnings.push(format!("stop {name:?} has invalid compass {text:?}; using its source range"));
                    stop.compass
                }
            },
        };
        self.placed.push(PlacedStop {
            name,
            manual: target,
            ranges,
            own_pipes: overrides.own_pipes.unwrap_or(stop.own_pipes),
            compass,
        });
    }

    /// Pull one rank (once per source rank, however many stops share
    /// it), its samples pointed at the source's own directory, its
    /// borrows followed so a unit rank's donor comes along even when
    /// no pulled stop names it.
    fn pull_rank(&mut self, source_idx: usize, old: RankId) -> RankId {
        if let Some(new) = self.rank_map.get(&(source_idx, old)) {
            return *new;
        }
        let index = self.ranks.len();
        let new = RankId(index as u32);
        self.rank_map.insert((source_idx, old), new);
        // Reserve the slot before following borrows: the donor chain
        // appends while this rank is mid-pull.
        self.ranks.push(Rank {
            id: new,
            name: String::new(),
            windchest: 0,
            velocity_volume: Default::default(),
            pipes: Vec::new(),
        });
        let organ = &self.sources[source_idx].1;
        let Some(source_rank) = organ.rank(old) else {
            self.warnings.push(format!(
                "a stop references rank {} which {:?} hasn't got",
                old.0, self.sources[source_idx].0
            ));
            return new;
        };
        let mut rank = source_rank.clone();
        let base = organ.base_path.clone();
        rank.id = new;
        rank.windchest = match rank.windchest {
            0 => 0,
            chest => self.chest_number(source_idx, chest),
        };
        for pipe in &mut rank.pipes {
            match &mut pipe.source {
                PipeSource::Sampled { attacks, releases } => {
                    for attack in attacks {
                        attack.path = base.join(&attack.path);
                    }
                    for release in releases {
                        release.path = base.join(&release.path);
                    }
                }
                PipeSource::Borrowed(target) => {
                    target.rank = self.pull_rank(source_idx, target.rank);
                }
                PipeSource::Silent => {}
            }
        }
        self.ranks[index] = rank;
        new
    }

    /// The composite windchest number for a source chest, pulling the
    /// chest (and the enclosures it sits in) on first use — so the
    /// composite carries exactly the wind and boxes its pipes need.
    fn chest_number(&mut self, source_idx: usize, old: u32) -> u32 {
        if let Some(new) = self.chest_map.get(&(source_idx, old)) {
            return *new;
        }
        let new = self.windchests.len() as u32 + 1;
        self.chest_map.insert((source_idx, old), new);
        let (alias, organ) = &self.sources[source_idx];
        let mut chest = organ
            .windchests
            .iter()
            .find(|c| c.number == old)
            .cloned()
            .unwrap_or_else(|| Windchest {
                number: old,
                name: format!("{alias} chest {old}"),
                enclosures: Vec::new(),
                tremulants: Vec::new(),
            });
        chest.number = new;
        chest.enclosures = chest
            .enclosures
            .clone()
            .into_iter()
            .filter_map(|e| self.enclosure_index(source_idx, e))
            .collect();
        chest.tremulants = chest
            .tremulants
            .clone()
            .into_iter()
            .filter_map(|t| self.tremulant_index(source_idx, t))
            .collect();
        self.windchests.push(chest);
        new
    }

    fn enclosure_index(&mut self, source_idx: usize, old: u32) -> Option<u32> {
        if let Some(new) = self.enclosure_map.get(&(source_idx, old)) {
            return Some(*new);
        }
        let organ = &self.sources[source_idx].1;
        let Some(enclosure) = organ.enclosures.get(old as usize) else {
            self.warnings.push(format!(
                "{:?}: a windchest sits in enclosure {old}, which it hasn't got",
                self.sources[source_idx].0
            ));
            return None;
        };
        let new = self.enclosures.len() as u32;
        self.enclosure_map.insert((source_idx, old), new);
        self.enclosures.push(enclosure.clone());
        Some(new)
    }

    fn tremulant_index(&mut self, source_idx: usize, old: u32) -> Option<u32> {
        if let Some(new) = self.tremulant_map.get(&(source_idx, old)) {
            return Some(*new);
        }
        let organ = &self.sources[source_idx].1;
        let Some(tremulant) = organ.tremulants.get(old as usize) else {
            self.warnings.push(format!(
                "{:?}: a windchest names tremulant {old}, which it hasn't got",
                self.sources[source_idx].0
            ));
            return None;
        };
        let new = self.tremulants.len() as u32;
        self.tremulant_map.insert((source_idx, old), new);
        self.tremulants.push(tremulant.clone());
        Some(new)
    }

    /// Source couplers ride along only when every manual they touch
    /// was pulled as a whole division — a lone stop doesn't drag its
    /// old console's couplers behind it.
    fn carry_couplers(&mut self) -> Vec<Coupler> {
        let mut carried = Vec::new();
        for (source_idx, (_, organ)) in self.sources.iter().enumerate() {
            let map = &self.division_map[source_idx];
            for coupler in &organ.couplers {
                let complete = coupler.routes.iter().all(|route| {
                    map.contains_key(&route.from_manual)
                        && route
                            .target
                            .as_ref()
                            .is_none_or(|t| map.contains_key(&t.manual))
                });
                if !complete {
                    continue;
                }
                let mut coupler = coupler.clone();
                for route in &mut coupler.routes {
                    route.from_manual = ManualId(map[&route.from_manual] as u32);
                    if let Some(target) = &mut route.target {
                        target.manual = ManualId(map[&target.manual] as u32);
                    }
                }
                carried.push((self.sources[source_idx].0.clone(), coupler));
            }
        }
        // Two sources' "Swell to Great" must stay tellable apart.
        let mut counts: HashMap<String, u32> = HashMap::new();
        for (_, coupler) in &carried {
            *counts.entry(coupler.name.to_lowercase()).or_insert(0) += 1;
        }
        carried
            .into_iter()
            .map(|(alias, mut coupler)| {
                if counts[&coupler.name.to_lowercase()] > 1 {
                    coupler.name = format!("{} — {alias}", coupler.name);
                }
                coupler
            })
            .collect()
    }

    /// Settle every manual's compass, turn the pitch-anchored ranges
    /// back into key indices (trimming what a declared compass cuts
    /// off), and produce the organ.
    fn finish(&mut self, name: String) -> Organ {
        let couplers = self.carry_couplers();
        for (index, manual) in self.manuals.iter_mut().enumerate() {
            let (low, high) = match self.declared[index] {
                Some(compass) => compass,
                None => {
                    let spans: Vec<(i32, i32)> = self
                        .placed
                        .iter()
                        .filter(|stop| stop.manual == index)
                        .flat_map(|stop| &stop.ranges)
                        .map(|r| (r.first_midi, r.first_midi + r.key_count - 1))
                        .collect();
                    match spans.iter().copied().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                    {
                        Some((low, high)) => (low.clamp(0, 127) as u8, high.clamp(0, 127) as u8),
                        // A stopless manual is a legitimate state (a
                        // division awaiting its first stop), not a
                        // fault: 61-key default compass, no warning.
                        None => (36, 96),
                    }
                }
            };
            manual.first_midi_note = low;
            manual.key_count = (high as i32 - low as i32 + 1) as u16;
            if let Some(def) = &self.hex_defs[index] {
                manual.hex = Some(resolve_hex(
                    def,
                    &manual.name,
                    low as u16,
                    manual.key_count,
                    &mut self.warnings,
                ));
            }
        }
        let stops = self
            .placed
            .iter()
            .enumerate()
            .map(|(index, placed)| {
                let manual = &self.manuals[placed.manual];
                let ranks: Vec<RankRange> = placed
                    .ranges
                    .iter()
                    .filter_map(|range| {
                        let mut first_key = range.first_midi - manual.first_midi_note as i32;
                        let mut key_count = range.key_count;
                        let mut first_pipe = range.first_pipe;
                        if first_key < 0 {
                            first_pipe -= first_key;
                            key_count += first_key;
                            first_key = 0;
                        }
                        key_count = key_count.min(manual.key_count as i32 - first_key);
                        (key_count > 0).then_some(RankRange {
                            rank: range.rank,
                            first_key: first_key as u16,
                            key_count: key_count as u16,
                            first_pipe: first_pipe as u16,
                        })
                    })
                    .collect();
                if ranks.is_empty() && !placed.ranges.is_empty() {
                    self.warnings.push(format!(
                        "stop {:?} lies entirely outside {:?}'s compass",
                        placed.name, manual.name
                    ));
                }
                Stop {
                    compass: placed.compass,
                    id: StopId(index as u32),
                    name: placed.name.clone(),
                    manual: ManualId(placed.manual as u32),
                    ranks,
                    own_pipes: placed.own_pipes,
                }
            })
            .collect();
        Organ {
            name,
            base_path: PathBuf::new(),
            manuals: std::mem::take(&mut self.manuals),
            stops,
            ranks: std::mem::take(&mut self.ranks),
            couplers,
            enclosures: std::mem::take(&mut self.enclosures),
            windchests: std::mem::take(&mut self.windchests),
            tremulants: std::mem::take(&mut self.tremulants),
            // Settled by `assemble` once the sources and the file's
            // own `[combinations]` have both had their say.
            combinations: aristide_model::CombinationScope::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aristide_model::{AttackSample, Pipe, PipeRef, ReleaseSample};

    /// A two-manual source: Great (36..96) with "Principal 8" on chest
    /// 1 (unenclosed), Swell (36..96) with "Hautbois 8" on chest 2
    /// inside an enclosure, a Swell-to-Great coupler, and a borrow in
    /// the Hautbois rank pointing at a donor rank no stop names.
    fn source(name: &str, base: &str) -> Organ {
        let pipe = |source: PipeSource| Pipe {
            nominal_frequency_hz: 440.0,
            pitch_tuning_cents: 0.0,
            pitch_correction_cents: 0.0,
            gain_db: 0.0,
            midi_key_number: None,
            midi_pitch_fraction_cents: None,
            accepts_retuning: true,
            sample_pitch_mode: Default::default(),
            source,
        };
        let sampled = |path: &str| {
            pipe(PipeSource::Sampled {
                attacks: vec![AttackSample {
                    path: PathBuf::from(path),
                    ..Default::default()
                }],
                releases: vec![ReleaseSample {
                    path: PathBuf::from(path),
                    ..Default::default()
                }],
            })
        };
        let rank = |id: u32, name: &str, windchest: u32, pipes: Vec<Pipe>| Rank {
            id: RankId(id),
            name: name.into(),
            windchest,
            velocity_volume: Default::default(),
            pipes,
        };
        Organ {
            name: name.into(),
            base_path: PathBuf::from(base),
            manuals: vec![
                Manual {
                    id: ManualId(0),
                    name: "Great".into(),
                    first_midi_note: 36,
                    key_count: 61,
                    kind: Default::default(),
                    hex: None,
                },
                Manual {
                    id: ManualId(1),
                    name: "Swell".into(),
                    first_midi_note: 36,
                    key_count: 61,
                    kind: Default::default(),
                    hex: None,
                },
            ],
            stops: vec![
                Stop {
                    compass: None,
                    id: StopId(10),
                    name: "Principal 8".into(),
                    manual: ManualId(0),
                    own_pipes: false,
                    ranks: vec![RankRange {
                        rank: RankId(1),
                        first_key: 0,
                        key_count: 61,
                        first_pipe: 0,
                    }],
                },
                Stop {
                    compass: None,
                    id: StopId(11),
                    name: "Hautbois 8".into(),
                    manual: ManualId(1),
                    own_pipes: false,
                    ranks: vec![RankRange {
                        rank: RankId(2),
                        first_key: 0,
                        key_count: 61,
                        first_pipe: 0,
                    }],
                },
            ],
            ranks: vec![
                rank(1, "Principal 8", 1, vec![sampled("prin.wav"), sampled("prin2.wav")]),
                rank(
                    2,
                    "Hautbois 8",
                    2,
                    vec![
                        sampled("haut.wav"),
                        pipe(PipeSource::Borrowed(PipeRef {
                            rank: RankId(3),
                            pipe: 0,
                        })),
                    ],
                ),
                rank(3, "Donor", 2, vec![sampled("donor.wav")]),
            ],
            couplers: vec![Coupler::simple("Swell to Great", ManualId(1), ManualId(0), 0)],
            enclosures: vec![
                Enclosure {
                    name: "Unused box".into(),
                    amp_minimum_level: 30.0,
                    midi_input_number: None,
                    displayed: false,
                },
                Enclosure {
                    name: "Swell box".into(),
                    amp_minimum_level: 20.0,
                    midi_input_number: None,
                    displayed: true,
                },
            ],
            windchests: vec![
                Windchest {
                    number: 1,
                    name: "Main".into(),
                    enclosures: vec![],
                    tremulants: vec![],
                },
                Windchest {
                    number: 2,
                    name: "Swell chest".into(),
                    enclosures: vec![1],
                    tremulants: vec![0],
                },
            ],
            tremulants: vec![aristide_model::Tremulant {
                name: "Tremblant".into(),
                kind: aristide_model::TremulantKind::Synth {
                    period_ms: 200.0,
                    amp_mod_depth_percent: 15.0,
                    start_rate: 10,
                    stop_rate: 6,
                },
            }],
            combinations: Default::default(),
        }
    }

    fn def(name: &str) -> Definition {
        Definition {
            name: name.into(),
            ..Default::default()
        }
    }

    fn manual(name: &str, low: Option<i64>, high: Option<i64>) -> ManualDef {
        ManualDef {
            name: name.into(),
            kind: None,
            low: low.map(KeySpec::Number),
            high: high.map(KeySpec::Number),
            temperament: None,
            edo: None,
            reference_key: None,
            reference_hz: None,
            transpose: None,
            scale: None,
            keymap: None,
            pipes: None,
            temperament_root: None,
            offsets: None,
            offset_cents: None,
            period: None,
            steps: None,
            start_key: None,
            hex: None,
        }
    }

    /// The editor's blank-organ path: manuals declared out of thin
    /// air, no sources at all — a playable (silent) instrument, with
    /// `kind = "pedal"` marking the pedalboard.
    #[test]
    fn declared_manuals_stand_without_sources() {
        let mut definition = def("Console vide");
        definition.manuals = vec![
            ManualDef {
                kind: Some("pedal".into()),
                ..manual("Pédale", Some(36), Some(67))
            },
            manual("Grand orgue", Some(36), Some(96)),
        ];
        let built = assemble(&definition, &[], Vec::new()).expect("assembles");
        let organ = &built.organ;
        assert_eq!(organ.manuals.len(), 2);
        assert!(organ.manuals[0].pedal());
        assert!(!organ.manuals[1].pedal());
        assert_eq!(organ.manuals[1].first_midi_note, 36);
        assert_eq!(organ.manuals[1].key_count, 61);
        assert!(organ.stops.is_empty());
    }

    /// Kinds are declared vocabulary, not deduction: `"microtonal"`
    /// comes through as-is (case aside), and a typo warns and falls
    /// back to a hand keyboard instead of failing the load.
    #[test]
    fn manual_kinds_parse_and_typos_warn() {
        let mut definition = def("Kinds");
        definition.manuals = vec![
            ManualDef {
                kind: Some("Microtonal".into()),
                ..manual("Bosanquet", Some(36), Some(96))
            },
            ManualDef {
                kind: Some("pedals".into()),
                ..manual("Oops", Some(36), Some(67))
            },
        ];
        let built = assemble(&definition, &[], Vec::new()).expect("assembles");
        assert_eq!(built.organ.manuals[0].kind, ManualKind::Microtonal);
        assert_eq!(built.organ.manuals[1].kind, ManualKind::Manual);
        assert!(
            built.warnings.iter().any(|warning| warning.contains("unknown kind")),
            "the typo is reported: {:?}",
            built.warnings
        );
    }

    /// A declared hex layout settles against the compass: absent
    /// fields follow the derived default (columns fitted to the
    /// declared step-vectors), note-named anchors parse, and wild
    /// dimensions clamp with a warning instead of failing the load.
    #[test]
    fn hex_layouts_settle_and_clamp() {
        let mut definition = def("Hexes");
        definition.manuals = vec![
            ManualDef {
                kind: Some("microtonal".into()),
                hex: Some(HexDef {
                    rows: None,
                    cols: None,
                    right: Some(2),
                    upright: Some(7),
                    anchor: Some(KeySpec::Name("C2".into())),
                }),
                ..manual("Wicki", Some(36), Some(96))
            },
            ManualDef {
                kind: Some("microtonal".into()),
                hex: Some(HexDef {
                    rows: Some(200),
                    cols: Some(9),
                    right: None,
                    upright: None,
                    anchor: None,
                }),
                ..manual("Wild", Some(36), Some(96))
            },
            manual("Plain", Some(36), Some(96)),
        ];
        let built = assemble(&definition, &[], Vec::new()).expect("assembles");
        let wicki = built.organ.manuals[0].hex.expect("declared layout kept");
        assert_eq!((wicki.rows, wicki.right, wicki.upright), (5, 2, 7));
        assert_eq!(wicki.anchor, 36, "C2 parses as a key number");
        assert!(
            wicki.key_at(wicki.cols - 1, wicki.rows - 1) >= 96,
            "columns fitted to reach the compass top: {wicki:?}"
        );
        let wild = built.organ.manuals[1].hex.expect("clamped, not dropped");
        assert_eq!((wild.rows, wild.cols), (HexLayout::MAX_ROWS, 9));
        assert!(
            built.warnings.iter().any(|warning| warning.contains("hex rows")),
            "the clamp is reported: {:?}",
            built.warnings
        );
        assert_eq!(built.organ.manuals[2].hex, None, "no declaration, no layout");
    }

    /// Declaring a manual makes the file explicit: sources contribute
    /// only what is pulled, rather than dumping whole sets onto an
    /// organ mid-edit. A file declaring nothing still takes everything.
    #[test]
    fn a_declaring_file_pulls_nothing_implicitly() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Édité");
        definition.manuals = vec![manual("Clavier", Some(36), Some(96))];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        assert_eq!(built.organ.manuals.len(), 1, "only the declared manual");
        assert!(built.organ.stops.is_empty(), "nothing pulled");
        let implicit = assemble(&def("Entier"), &sources, Vec::new()).expect("assembles");
        assert!(!implicit.organ.stops.is_empty(), "an undeclared file takes it all");
    }

    /// A defined swell box closes over exactly its own pipes: a chest
    /// shared with non-member ranks (here the Hautbois' borrow donor)
    /// is split, and the donor — whose pipes stand outside the box —
    /// keeps speaking unenclosed.
    /// `own_pipes` on a pull overrides the source stop's declaration;
    /// absent, the source's own (default shared) stands.
    #[test]
    fn own_pipes_rides_a_stop_pull() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Owned");
        definition.manuals = vec![manual("Solo", None, None)];
        definition.stops = vec![
            StopPull {
                from: "A".into(),
                manual: None,
                stop: "Hautbois 8".into(),
                on: "Solo".into(),
                rename: None,
                pitch_label: None,
                own_pipes: Some(true),
                compass: Some("C3..B4".into()),
            },
            StopPull {
                from: "A".into(),
                manual: None,
                stop: "Principal 8".into(),
                on: "Solo".into(),
                rename: None,
                pitch_label: None,
                own_pipes: None,
                compass: None,
            },
        ];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let stop = |name: &str| {
            built
                .organ
                .stops
                .iter()
                .find(|s| s.name == name)
                .expect("stop placed")
        };
        assert!(stop("Hautbois 8").own_pipes);
        assert_eq!(stop("Hautbois 8").compass, Some((48, 71)));
        assert_eq!(stop("Principal 8").compass, None);
        assert!(!stop("Principal 8").own_pipes);
    }

    #[test]
    fn a_defined_enclosure_splits_shared_chests() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Boxed");
        definition.manuals = vec![manual("Solo", None, None)];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: None,
            stop: "Hautbois 8".into(),
            on: "Solo".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        definition.enclosure_defs = vec![EnclosureDef {
            name: "Boîte".into(),
            stops: vec!["Hautbois 8".into()],
            manuals: Vec::new(),
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        let boxed = organ.enclosures.last().expect("the box exists");
        assert_eq!(boxed.name, "Boîte");
        assert!(boxed.displayed);
        let box_index = organ.enclosures.len() as u32 - 1;
        // The Hautbois rank moved to a chest of its own inside the box;
        // the donor stayed on the shared chest, outside.
        let hautbois = &organ.ranks[0];
        let donor = &organ.ranks[1];
        assert_ne!(hautbois.windchest, donor.windchest, "the shared chest split");
        let chest_of = |number: u32| {
            organ
                .windchests
                .iter()
                .find(|c| c.number == number)
                .expect("chest exists")
        };
        assert!(chest_of(hautbois.windchest).enclosures.contains(&box_index));
        assert!(!chest_of(donor.windchest).enclosures.contains(&box_index));
        // The carried Swell box still encloses both, as in the source.
        assert!(!chest_of(hautbois.windchest).enclosures.is_empty());
    }

    /// A box over a whole manual needs no split when every rank on the
    /// chest belongs to it; an empty box still exists, because the
    /// editor makes the box first and fills it afterwards.
    #[test]
    fn enclosures_by_manual_and_empty_boxes() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Boxed");
        definition.manuals = vec![manual("Solo", None, None)];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: None,
            stop: "Principal 8".into(),
            on: "Solo".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        definition.enclosure_defs = vec![
            EnclosureDef {
                name: "Générale".into(),
                stops: Vec::new(),
                manuals: vec!["Solo".into()],
            },
            EnclosureDef {
                name: "Vide".into(),
                stops: Vec::new(),
                manuals: Vec::new(),
            },
        ];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        let general = organ.enclosures.iter().position(|e| e.name == "Générale").unwrap() as u32;
        let principal = &organ.ranks[0];
        let chest = organ
            .windchests
            .iter()
            .find(|c| c.number == principal.windchest)
            .expect("chest exists");
        assert!(chest.enclosures.contains(&general), "no split needed, chest joins the box");
        assert!(
            organ.enclosures.iter().any(|e| e.name == "Vide"),
            "an empty box exists for the editor to fill"
        );
    }

    #[test]
    fn wrapping_sources_preserves_compass_couplers_and_names() {
        let sources = vec![
            ("A".to_string(), source("A", "/a")),
            ("B".to_string(), source("B", "/b")),
        ];
        let built = assemble(&def("Both"), &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        let names: Vec<&str> = organ.manuals.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Great", "Swell", "Great — B", "Swell — B"]);
        for manual in &organ.manuals {
            assert_eq!((manual.first_midi_note, manual.key_count), (36, 61));
        }
        // Both sources' couplers carried, routed within their own
        // manuals, names disambiguated.
        assert_eq!(organ.couplers.len(), 2);
        assert!(organ.couplers[0].couples(ManualId(1), ManualId(0)));
        assert!(organ.couplers[1].couples(ManualId(3), ManualId(2)));
        assert_eq!(organ.couplers[1].name, "Swell to Great — B");
        // Stop ranges land exactly where the sources put them.
        assert_eq!(organ.stops.len(), 4);
        assert_eq!(organ.stops[3].manual, ManualId(3));
        assert_eq!(organ.stops[3].ranks[0].first_key, 0);
        // B's registration decisions can follow their stop across.
        assert_eq!(built.stop_map[&(1, StopId(11))], organ.stops[3].id);
        // Wrapping is faithful: ALL wind and boxes carried, in source
        // order, so A's chest numbers survive unchanged.
        assert_eq!(organ.enclosures.len(), 4);
        assert_eq!(organ.windchests.len(), 4);
        assert_eq!(organ.windchests[0].number, 1);
        assert_eq!(organ.windchests[1].enclosures, vec![1]);
        assert_eq!(organ.windchests[3].enclosures, vec![3]);
        assert_eq!(organ.ranks.iter().map(|r| r.windchest).collect::<Vec<_>>(), [1, 2, 2, 3, 4, 4]);
    }

    #[test]
    fn stop_pull_anchors_by_pitch_and_trims_to_compass() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Solo");
        definition.manuals = vec![manual("Solo", Some(48), Some(96))];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: None,
            stop: "Principal 8".into(),
            on: "Solo".into(),
            rename: Some("Montre 8".into()),
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        assert_eq!(organ.stops.len(), 1);
        assert_eq!(organ.stops[0].name, "Montre 8");
        // Source keys meant MIDI 36..96; the manual starts at 48, so
        // the first 12 keys fall away and the pipes shift with them.
        let range = &organ.stops[0].ranks[0];
        assert_eq!(range.first_key, 0);
        assert_eq!(range.first_pipe, 12);
        assert_eq!(range.key_count, 49);
        // Only the Principal rank came along — not the whole organ.
        assert_eq!(organ.ranks.len(), 1);
        assert!(organ.couplers.is_empty());
        // Sample paths absorbed the source root.
        let (attacks, _) = organ.ranks[0].pipes[0].samples().unwrap();
        assert_eq!(attacks[0].path, PathBuf::from("/a/prin.wav"));
    }

    #[test]
    fn borrows_pull_their_donor_rank() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Reed");
        definition.manuals = vec![manual("Solo", None, None)];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: None,
            stop: "Hautbois 8".into(),
            on: "Solo".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        // The Hautbois rank and its donor, nothing else.
        assert_eq!(organ.ranks.len(), 2);
        let PipeSource::Borrowed(target) = &organ.ranks[0].pipes[1].source else {
            panic!("expected a borrow");
        };
        assert_eq!(target.rank, organ.ranks[1].id);
        assert!(organ
            .sounding_pipe(PipeRef {
                rank: organ.ranks[0].id,
                pipe: 1
            })
            .is_some());
        // An undeclared compass wraps what landed: 61 keys from 36.
        assert_eq!(organ.manuals[0].first_midi_note, 36);
        assert_eq!(organ.manuals[0].key_count, 61);
    }

    #[test]
    fn only_referenced_wind_and_boxes_carried() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Reed");
        definition.manuals = vec![manual("Solo", None, None)];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: None,
            stop: "Hautbois 8".into(),
            on: "Solo".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        // Chest 2 only, renumbered to 1; its box only, index 0; the
        // unused box and chest 1 stayed home.
        assert_eq!(organ.windchests.len(), 1);
        assert_eq!(organ.windchests[0].number, 1);
        assert_eq!(organ.windchests[0].enclosures, vec![0]);
        assert_eq!(organ.enclosures.len(), 1);
        assert_eq!(organ.enclosures[0].name, "Swell box");
        assert_eq!(organ.ranks[0].windchest, 1);
    }

    #[test]
    fn division_pull_onto_shared_manual() {
        let sources = vec![
            ("A".to_string(), source("A", "/a")),
            ("B".to_string(), source("B", "/b")),
        ];
        let mut definition = def("One manual to rule them");
        definition.manuals = vec![manual("Great", Some(36), Some(96))];
        definition.divisions = vec![
            DivisionPull {
                from: "A".into(),
                manual: "Great".into(),
                on: Some("Great".into()),
                except: Vec::new(),
                rename: BTreeMap::new(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
            DivisionPull {
                from: "B".into(),
                manual: "Swell".into(),
                on: Some("Great".into()),
                except: Vec::new(),
                rename: BTreeMap::new(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
        ];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        assert_eq!(organ.manuals.len(), 1);
        assert_eq!(organ.stops.len(), 2);
        assert!(organ.stops.iter().all(|s| s.manual == ManualId(0)));
        // A coupler whose Swell wasn't division-pulled must not ride
        // along on either side.
        assert!(organ.couplers.is_empty());
    }

    #[test]
    fn unknown_alias_errors() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Broken");
        definition.stops = vec![StopPull {
            from: "nope".into(),
            manual: None,
            stop: "Principal 8".into(),
            on: "Great".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        assert!(assemble(&definition, &sources, Vec::new()).is_err());
    }

    /// A pull whose `on` names a manual the organ no longer declares is
    /// dropped with a warning, exactly like a dangling [[move]]: these
    /// lines are gesture-recorded (a stop-move racing a rename's
    /// rebuild wrote stale names in the field, 2026-08-21), and a stale
    /// one must never brick the organ file.
    #[test]
    fn dangling_pull_targets_warn_and_skip() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Healed");
        definition.manuals = vec![manual("Great", Some(36), Some(96))];
        definition.stops = vec![
            StopPull {
                from: "A".into(),
                manual: None,
                stop: "Principal 8".into(),
                on: "Great".into(),
                rename: None,
                pitch_label: None,
            own_pipes: None,
            compass: None,
            },
            StopPull {
                from: "A".into(),
                manual: None,
                stop: "Hautbois 8".into(),
                on: "First Manual".into(), // renamed since; must not brick
                rename: None,
                pitch_label: None,
            own_pipes: None,
            compass: None,
            },
        ];
        definition.divisions = vec![DivisionPull {
            from: "A".into(),
            manual: "Swell".into(),
            on: Some("Choir".into()), // likewise gone
            except: Vec::new(),
            rename: BTreeMap::new(),
            pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("still assembles");
        assert_eq!(built.organ.stops.len(), 1, "the resolvable pull lands");
        assert_eq!(built.organ.stops[0].name, "Principal 8");
        assert_eq!(built.organ.manuals.len(), 1, "no manual conjured");
        assert_eq!(
            built.warnings.len(),
            2,
            "both dangling refs reported: {:?}",
            built.warnings
        );
        assert!(built.warnings.iter().all(|w| w.contains("skipped")));
    }

    /// A [[division]] pull can leave stops behind (`except`) and give
    /// the rest console names of their own (`rename` map) — how the
    /// console edits one stop of a whole-division pull without
    /// rewriting the pull as an inventory. Provenance records where
    /// every assembled stop came from, and how.
    #[test]
    fn division_except_and_rename_shape_the_pull() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Trimmed");
        definition.manuals = vec![manual("Great", Some(36), Some(96))];
        definition.divisions = vec![
            DivisionPull {
                from: "A".into(),
                manual: "Great".into(),
                on: Some("Great".into()),
                except: vec!["Principal".into(), "Ghost".into()],
                rename: BTreeMap::new(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
            DivisionPull {
                from: "A".into(),
                manual: "Swell".into(),
                on: Some("Great".into()),
                except: Vec::new(),
                rename: [
                    ("Hautbois 8".to_string(), "Oboe d'amore".to_string()),
                    ("Nobody".to_string(), "Nothing".to_string()),
                ]
                .into_iter()
                .collect(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
        ];
        definition.stops = vec![StopPull {
            from: "A".into(),
            manual: Some("Great".into()),
            stop: "Principal 8".into(),
            on: "Great".into(),
            rename: None,
            pitch_label: None,
            own_pipes: None,
            compass: None,
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let names: Vec<&str> = built.organ.stops.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            ["Oboe d'amore", "Principal 8"],
            "excepted stop left behind, renamed stop wears its console name"
        );
        assert_eq!(
            built.provenance[0],
            StopProvenance {
                source: "A".into(),
                source_manual: "Swell".into(),
                source_stop: "Hautbois 8".into(),
                via_division: true,
                blank: false,
            }
        );
        assert_eq!(
            built.provenance[1],
            StopProvenance {
                source: "A".into(),
                source_manual: "Great".into(),
                source_stop: "Principal 8".into(),
                via_division: false,
                blank: false,
            }
        );
        assert!(
            built.warnings.iter().any(|w| w.contains("except \"Ghost\"")),
            "a stale except pattern is reported: {:?}",
            built.warnings
        );
        assert!(
            built.warnings.iter().any(|w| w.contains("\"Nobody\"")),
            "a rename naming no pulled stop is reported: {:?}",
            built.warnings
        );
    }

    /// A blank stop is a stop with no pipes: it lands on its manual after
    /// the pulls, a move carries it like any other, and a missing manual
    /// fails loudly.
    #[test]
    fn blank_stops_have_no_ranks_and_move_like_any_stop() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Blank");
        definition.manuals = vec![manual("Great", Some(36), Some(96)), manual("Solo", Some(48), Some(96))];
        definition.blanks = vec![BlankStop { name: "Idea".into(), on: "Great".into() }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let idea = built.organ.stops.iter().find(|s| s.name == "Idea").expect("placed");
        assert!(idea.ranks.is_empty());
        assert_eq!(idea.manual, built.organ.manuals[0].id);
        assert!(built.provenance.last().is_some_and(|p| p.blank && p.source_stop == "Idea"));

        definition.moves = vec![MoveDef { stop: "Idea".into(), from: "Great".into(), to: "Solo".into() }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let idea = built.organ.stops.iter().find(|s| s.name == "Idea").expect("placed");
        assert_eq!(idea.manual, built.organ.manuals[1].id);

        definition.blanks[0].on = "Nowhere".into();
        assert!(assemble(&definition, &sources, Vec::new()).is_err());
    }

    /// A [[move]] relocates a pulled stop by name after all pulls,
    /// with the ranges re-anchored by pitch onto the new manual.
    #[test]
    fn moves_relocate_stops_after_pulls() {
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let mut definition = def("Rearranged");
        definition.manuals = vec![
            manual("Great", Some(36), Some(96)),
            manual("Solo", Some(48), Some(96)),
        ];
        definition.divisions = vec![
            DivisionPull {
                from: "A".into(),
                manual: "Great".into(),
                on: Some("Great".into()),
                except: Vec::new(),
                rename: BTreeMap::new(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
            DivisionPull {
                from: "A".into(),
                manual: "Swell".into(),
                on: Some("Great".into()),
                except: Vec::new(),
                rename: BTreeMap::new(),
                pitch_label: BTreeMap::new(),
            own_pipes: BTreeMap::new(),
            compass: BTreeMap::new(),
            },
        ];
        definition.moves = vec![MoveDef {
            stop: "Hautbois 8".into(),
            from: "Great".into(),
            to: "Solo".into(),
        }];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        let organ = &built.organ;
        let hautbois = organ.stops.iter().find(|s| s.name == "Hautbois 8").unwrap();
        assert_eq!(hautbois.manual, organ.manuals[1].id);
        // Source keys meant MIDI 36..96; Solo starts at 48 — trimmed
        // and re-anchored, pipes shifted with the cut.
        assert_eq!(hautbois.ranks[0].first_key, 0);
        assert_eq!(hautbois.ranks[0].first_pipe, 12);
        // The Principal stayed home.
        assert_eq!(organ.stops[0].manual, organ.manuals[0].id);
    }

    #[test]
    fn per_manual_tuning_and_coupler_drops_parse() {
        let text = r#"
name = "Two pitches"

[sources]
a = "a.organ"

[[manual]]
name = "Great"

[[manual]]
name = "Positif"
temperament = "meantone"
a4_hz = 415.0

[couplers]
drop = ["Swell to Great"]
"#;
        let definition: Definition = toml::from_str(text).expect("parses");
        assert_eq!(definition.couplers.drop, ["Swell to Great"]);
        let sources = vec![("A".to_string(), source("A", "/a"))];
        let built = assemble(&definition, &sources, Vec::new()).expect("assembles");
        assert_eq!(
            built.manual_tuning,
            [ManualTuningDef {
                edo: None,
                manual: 1,
                temperament: Some("meantone".to_string()),
                reference_key: None,
                reference_hz: Some(415.0),
                transpose: None,
                scale: None,
                keymap: None,
                pipes: None,
                temperament_root: None,
                offsets: None,
                offset_cents: None,
                period: None,
                steps: None,
                start_key: None,
            }]
        );
        assert_eq!(built.sidecar.couplers.drop, ["Swell to Great"]);
    }

    /// `[console.layout]` is purely cosmetic console-canvas geometry:
    /// it parses into `Definition.console.layout`, and a file without
    /// the section at all still parses (the default is empty).
    #[test]
    fn console_layout_round_trips_and_is_optional() {
        let text = r#"
name = "Laid out"

[console.layout]
"keyboard:Great" = { x = 0.42, y = 0.31 }
"jamb:Great" = { x = 0.02, y = 0.2 }
couplers = { x = 0.5, y = 0.9 }
"#;
        let definition: Definition = toml::from_str(text).expect("parses");
        assert_eq!(definition.console.layout.len(), 3);
        let great_kb = definition.console.layout["keyboard:Great"];
        assert_eq!((great_kb.x, great_kb.y), (0.42, 0.31));
        let great_jamb = definition.console.layout["jamb:Great"];
        assert_eq!((great_jamb.x, great_jamb.y), (0.02, 0.2));

        let bare: Definition = toml::from_str("name = \"Bare\"\n").expect("parses");
        assert!(bare.console.layout.is_empty());
    }

    #[test]
    fn the_doc_example_parses() {
        let text = r#"
name = "Frankenorgan"

[sources]
anne = "../sets/st-anne/demo.organ"
gib = "/sets/giubiasco/giubiasco.organ"

[[manual]]
name = "Great"
low = "C2"
high = "C7"

[[division]]
from = "gib"
manual = "hauptwerk"
on = "Great"

[[stop]]
from = "anne"
stop = "trompette"
on = "Great"
rename = "Trompette royale"

[[couplers.define]]
name = "Great sub"
[[couplers.define.route]]
from = "Great"
to = "Great"
shift = -12

[[midi.input]]
manual = "Great"
device = "KeyLab 61"
channel = 1

[[midi.control]]
device = "KeyLab 61"
trigger = "cc:64"
action = "tremulant"

[tuning]
temperament = "equal"
a4_hz = 415.0
"#;
        let definition: Definition = toml::from_str(text).expect("parses");
        assert_eq!(definition.sources.len(), 2);
        assert_eq!(definition.manuals[0].name, "Great");
        assert_eq!(definition.midi.inputs[0].device, "KeyLab 61");
        assert_eq!(definition.to_sidecar().tuning.reference_hz, Some(415.0));
        assert_eq!(definition.couplers.define[0].routes[0].shift, -12);
    }
}
