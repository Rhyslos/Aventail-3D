//! `.avtl` project files: saving a document and opening it again
//! (DESIGN.md §8, decisions [0007](../../../docs/decisions/0007-rhy-project-format.md),
//! [0010](../../../docs/decisions/0010-avtl-file-extension.md) and
//! [0024](../../../docs/decisions/0024-saving-projects.md)).
//!
//! A file is a 20-byte header followed by the body:
//!
//! | Bytes | What |
//! |---|---|
//! | 0–3 | The signature `AVTL`, so a project is recognised at once |
//! | 4–7 | The format version (little-endian), so old files can be upgraded and newer ones refused clearly |
//! | 8–11 | Flags; bit 0 says the body is zstd-compressed. Other bits are reserved and must be 0 |
//! | 12–19 | The body's length in bytes |
//! | 20– | The body: the file model of that version (`project/v1.rs` and on), encoded with postcard (from version 39 with CBOR) |
//! | after the body | From version 115, the painted tiles, if there are any (`project/v115.rs`) |
//!
//! Reading never trusts the file: lengths are checked before anything is
//! allocated, the unpacked body is capped, every list is paid for from a
//! memory budget while it is read, counts of objects, edits and polygons
//! are held to the limits rulebook ([`crate::limits`]), and every value
//! is checked before it becomes part of a scene. Problems come back as a
//! [`ProjectError`] in plain words; reading never panics.

mod v1;
mod v10;
mod v100;
mod v101;
mod v102;
mod v103;
mod v104;
mod v105;
mod v106;
pub(crate) mod v107;
pub(crate) mod v108;
pub(crate) mod v109;
mod v11;
pub(crate) mod v110;
pub(crate) mod v111;
pub(crate) mod v112;
pub(crate) mod v113;
pub(crate) mod v114;
mod v115;
mod v116;
mod v117;
mod v118;
mod v12;
mod v120;
mod v121;
pub(crate) mod v122;
pub(crate) mod v123;
pub(crate) mod v124;
pub(crate) mod v125;
pub(crate) mod v127;
mod v13;
mod v14;
mod v15;
mod v16;
mod v17;
mod v18;
mod v19;
mod v2;
mod v20;
mod v21;
mod v22;
mod v23;
mod v24;
mod v25;
mod v26;
mod v27;
mod v28;
mod v29;
mod v3;
mod v30;
mod v31;
mod v32;
mod v33;
mod v34;
mod v35;
mod v36;
mod v37;
mod v38;
mod v39;
mod v4;
mod v40;
mod v41;
mod v43;
mod v45;
mod v5;
mod v50;
mod v51;
mod v52;
mod v53;
mod v54;
mod v55;
mod v56;
mod v58;
mod v59;
mod v6;
mod v60;
mod v61;
mod v62;
mod v63;
pub(crate) mod v64;
mod v65;
mod v66;
pub(crate) mod v67;
mod v68;
mod v69;
mod v7;
mod v70;
mod v71;
mod v72;
mod v73;
mod v74;
mod v75;
mod v76;
mod v77;
mod v78;
mod v79;
mod v8;
mod v80;
mod v81;
mod v82;
mod v83;
mod v84;
mod v85;
mod v86;
mod v87;
mod v88;
mod v89;
mod v9;
mod v90;
mod v91;
mod v92;
mod v93;
mod v94;
pub(crate) mod v95;
mod v96;
mod v97;
pub(crate) mod v98;
mod v99;

use scene::Document;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use words::{text, tr, trf};

/// The signature every project file starts with.
pub const SIGNATURE: [u8; 4] = *b"AVTL";
/// The format version this app writes.
///
/// Version 42 (decision 0141) is version 41's model with one more kind of
/// recorded edit, an improved bevel (`v23::OperationV23::Improved`): a
/// version of its own, so an older app says it needs updating instead of
/// failing to read the edit.
///
/// Version 43 (decision 0142) is version 41's model with each object's
/// modifier stack (`v43::ProjectV43`). A new kind of modifier moves it up
/// by one again.
///
/// Version 44 (decision 0143) is version 43 with the Subdivide modifier
/// (`v43::KindV43::Subdivide`) and creases, one more kind of recorded
/// edit (`v37::OperationV37::SetCreases`).
///
/// Version 45 (decision 0144) is version 44 with lattice cages
/// (`v45::LatticeV45`) and the Lattice modifier (`v43::KindV43::Lattice`).
///
/// Version 46 (decision 0145) is version 45 with the Decimate modifier
/// (`v43::KindV43::Decimate`).
///
/// Version 47 (decision 0146) is version 46 with the Scatter modifier
/// (`v43::KindV43::Scatter`).
///
/// Version 48 (decision 0147) is version 47 with the Bend along curve and
/// Shrinkwrap modifiers (`v43::KindV43::BendAlongCurve` and `Shrinkwrap`).
///
/// Version 49 (decision 0148) is version 48 with the Weighted normals
/// modifier (`v43::KindV43::WeightedNormals`).
///
/// Version 50 (decision 0149) is version 49 with the Live bevel modifier
/// (`v43::KindV43::LiveBevel`) and bevel weights, one more kind of
/// recorded edit (`v37::OperationV37::SetBevelWeights`).
///
/// Version 51 (decision 0150) is version 50 with the Quadify modifier
/// (`v43::KindV43::Quadify`) and the one-off Quadify, one more kind of
/// recorded edit (`v37::OperationV37::Quadify`).
///
/// Version 52 (decision 0151) is version 51 with collision in parts
/// (*Wrapped in parts*) and its settings (`v52::CollisionPartsV52`, in
/// each object's development settings).
///
/// Version 53 (decision 0152) is version 52 with the Weld by distance
/// modifier (`v43::KindV43::WeldByDistance`) and the one-off Weld by
/// distance now, one more kind of recorded edit
/// (`v37::OperationV37::WeldByDistance`).
///
/// Version 54 (decision 0153) is version 53 with the Array modifier
/// (`v43::KindV43::Array`).
///
/// Version 55 (decision 0154) is version 54 with the Shell modifier
/// (`v43::KindV43::Shell`).
///
/// Version 56 (decision 0155) is version 55 with each object's levels of
/// detail (`v56::LodsV56`, in each object's development settings).
///
/// Version 57 (decision 0156) is version 56 with the Live bevel's *Soft
/// bevels* switch (`v50::LiveBevelV50::soften`), which the game bevel
/// turns on.
///
/// Version 58 (decision 0157) is version 57 with the Displace modifier
/// (`v43::KindV43::Displace`, its settings in `v58::DisplaceV58`).
///
/// Version 59 (decision 0158) is version 58 with the *Bend, twist or
/// taper* modifier (`v43::KindV43::BendTwistTaper`, its settings in
/// `v59::AxisDeformV59`).
///
/// Version 60 (decision 0159) is version 59 with the Struts modifier
/// (`v43::KindV43::Struts`, its settings in `v60::StrutsV60`).
///
/// Version 61 (decision 0160) is version 60 with the project's kit grid
/// (`v43::ProjectV43::kit_grid`, see `v61`).
///
/// Version 62 (decision 0161) is version 61 with the Triangulate modifier
/// (`v43::KindV43::Triangulate`, its settings in `v62::TriangulateV62`).
///
/// Version 63 (decision 0165) is version 62 with each modifier's id
/// (`v43::ModifierV43::id`) and the details of each object's levels of
/// detail (`v63::LevelsV63`: reduced or not, budget, changes to the
/// modifiers, a shape made by hand).
///
/// Version 64 (decision 0177) is version 63 with the project's texture
/// sets (`v64::PaintV64`: each material's painted layers, tile by tile).
///
/// Version 65 (decision 0179) is version 64 with the strokes painted on
/// each paint layer (`v65::StrokeV65`: the brush and each dab).
///
/// Version 66 (decision 0181) is version 65 with fill layers, groups,
/// clipping and the blend modes beyond Normal (see `v66`).
///
/// Version 67 (decision 0182) is version 66 with layer masks and what the
/// polygon fill tool filled (see `v67`).
///
/// Version 68 (decision 0183) is version 67 with the project's colour
/// palettes (see `v68`).
///
/// Version 69 (decision 0184) is version 68 with each brush dab's
/// strength (see `v69`).
///
/// Version 70 (decision 0185) is version 69 with each stroke's brush tip
/// (see `v70`).
///
/// Version 71 (decision 0186) is version 70 with strokes of the effect
/// brushes, projection and clone (see `v71`).
///
/// Version 72 (decision 0194) is version 71 with gradient fill layers
/// (see `v72`).
///
/// Version 73 (decision 0195) is version 72 with smart masks (see `v73`).
///
/// Version 74 (decision 0196) is version 73 with light-and-shade layers
/// (see `v74`).
///
/// Version 75 (decision 0199) is version 74 with gradients across parts
/// or UV pieces and light and shade's warmth (see `v75`).
///
/// Version 76 (decision 0201) is version 75 with objects' outlines (see
/// `v76`).
///
/// Version 77 (decision 0205) is version 76 with painted vertex colours,
/// one more kind of recorded edit (see `v77`).
///
/// Version 78 (decision 0207) is version 77 with the realism channels:
/// each texture set's realism switch and each layer's roughness, metal
/// and glow (see `v78`).
///
/// Version 79 (decision 0209) is version 78 with the wear, dirt and rust
/// smart masks (see `v79`).
///
/// Version 80 (decision 0210) is version 79 with material layers (see
/// `v80`).
///
/// Version 81 (decision 0211) is version 80 with the height channel (see
/// `v81`).
///
/// Version 82 (decision 0212) is version 81 with the live preview switch
/// of the game project folder (see `v82`).
///
/// Version 83 (decision 0217) is version 82 with how each brush stroke's
/// dabs were laid on the surface (see `v83`).
///
/// Version 84 is version 83 with each texture set's glow strength (see
/// `v84`).
///
/// Version 85 is version 84 with moves made with texture lock on (see
/// `v85`).
///
/// Version 86 (decision 0235) is version 85 with projected and
/// world-aligned UVs (see `v86`).
///
/// Version 87 (decision 0236) is version 86 with UVs set corner by corner
/// (see `v87`).
///
/// Version 88 (decision 0240) is version 87 with pieces' packing values
/// (see `v88`).
///
/// Version 89 (decision 0241) is version 88 with changes to UV sets (see
/// `v89`).
///
/// Version 90 (decision 0242) is version 89 with lightmap UVs made (see
/// `v90`).
///
/// Version 91 (decision 0246) is version 90 with the project's unwrap
/// recipes (see `v91`).
///
/// Version 92 (decision 0248) is version 91 with UV intents set (see
/// `v92`).
///
/// Version 93 (decision 0251) is version 92 with the baker's cage
/// painted (see `v93`).
///
/// Version 94 (decision 0254) is version 93 with the Bake window's
/// settings (see `v94`).
///
/// Version 95 (decision 0257) is version 94 with the project's material
/// graphs (see `v95`).
///
/// Version 96 (decision 0259) is version 95 with gradient settings in
/// material graphs (see `v96`).
///
/// Version 97 (decision 0261) is version 96 with graph fill layers and
/// the settings graphs show in the painter (see `v97`).
///
/// Version 98 (decision 0263) is version 97 with the project's own boxes
/// (see `v98`).
///
/// Version 99 (decision 0270) is version 98 with graph fills' Tiling (see
/// `v99`).
/// Version 100 (decision 0273) is version 99 with what is drawn on each
/// Shape box's canvas (see `v100`).
/// Version 101 (decision 0274) is version 100 with assemblies: each drawn
/// piece's place, colour, height, link and group (see `v101`).
/// Version 102 (decision 0275) is version 101 with each drawn piece's
/// seed, edge, varying and vein (see `v102`).
/// Version 103 (decision 0277) is version 102 with animated materials:
/// each graph's moment to bake and each box's settings marked "change in
/// the game" (see `v103`).
/// Version 104 (decision 0278) is version 103 with bypassed boxes and
/// the reroute dots wires bend through (see `v104`).
/// Version 105 (decision 0280) is version 104 with each graph's
/// variations and the variation a graph fill shows (see `v105`).
/// Version 106 (decision 0281) is version 105 where a graph's setting may
/// name one of the project's palettes (see `v106`).
/// Version 107 (decision 0282) is version 106 with what is painted on
/// each Painted box (see `v107`).
/// Version 108 (decision 0284) is version 107 with the photo or painting
/// brought in on each Image box (see `v108`).
/// Version 109 (decision 0285) is version 108 with the small pictures
/// held by each Stamps box (see `v109`).
/// Version 110 (decision 0292) is version 109 with the tags of each graph
/// and own box (see `v110`).
/// Version 111 (decision 0293) is version 110 with Seam blend layers: the
/// seams each blends, how wide and what it was made from (see `v111`).
/// Version 112 (decision 0304) is version 111 with Sculpt layers: each
/// point's move along the surface, packed in chunks (see `v112`).
/// Version 113 (decision 0307) is version 112 with the scripts kept with
/// the project: each one's file name and text (see `v113`).
/// Version 114 (decision 0310) is version 113 with each Sculpt layer's
/// mask, packed in chunks (see `v114`).
/// Version 115 (decision 0319) is version 114 with the painted tiles in a
/// part of their own after the scene, each packed on its own (see `v115`).
/// Version 116 (decision 0324) is version 115 with more about where each
/// edit's elements were, and those of the edits and modifiers that kept
/// nothing before (see `v116`).
///
/// Version 117 (decision 0333) is version 116 with how each brush stroke
/// was worked out and which way it went, for strokes painted again (see
/// `v117`).
///
/// Version 118 (decision 0337) is version 117 with a third way strokes
/// are worked out, and what they go by (see `v118`).
///
/// Version 119 (decisions 0342 and 0343) is version 118 with layers whose
/// see-through part is locked (`v64::LayerV64::locked`), strokes painted on
/// one (`v65::StrokeV65::locked`), and four more ways of mixing layers.
///
/// Version 120 (decision 0346) is version 119 with Unwrap History:
/// versions of the unwrap with the painting on it, in place of layout
/// snapshots (see `v120`).
///
/// Version 121 (decision 0348) is version 120 with Colour change layers
/// (see `v121`).
///
/// Version 122 (decision 0349) is version 121 with how a stroke's dabs were
/// shaped, lay and varied, and the pictures its tip was (see `v122`).
///
/// Version 123 (decision 0350) is version 122 with the clean shapes a
/// stroke laid (see `v123`).
///
/// Version 124 (decision 0351) is version 123 with how a stroke's dabs grew
/// from it (see `v124`).
///
/// Version 125 (decision 0353) is version 124 with decals (see `v125`).
///
/// Version 126 (decision 0360) is version 125 with one more kind of
/// recorded edit, a bevel with clean ends (`v23::OperationV23::CleanEnds`):
/// an app reading up to 125 would fail on it.
///
/// Version 127 (decisions 0355 to 0357) is version 126 with touched-up
/// smart masks, textures that tile and a reference picture (see `v127`).
pub const FORMAT_VERSION: u32 = 127;
/// Flag: the body is compressed with zstd.
const FLAG_ZSTD: u32 = 1;
/// The flags this version knows.
const KNOWN_FLAGS: u32 = FLAG_ZSTD;
/// The header's size in bytes.
const HEADER_LEN: usize = 20;
/// The largest body (the scene, from version 115 without its painted
/// tiles), packed or unpacked, a file may have (the limits rulebook,
/// [`crate::limits`]). Anything larger is taken as damaged rather than
/// read into memory.
const MAX_BODY: u64 = crate::limits::MAX_UNPACKED;
/// How hard zstd works: a good balance of speed and size for scenes.
const ZSTD_LEVEL: i32 = 3;

/// Why a project couldn't be saved or opened, in plain words.
#[derive(Debug)]
pub enum ProjectError {
    /// The file isn't a project file (it doesn't start with `AVTL`).
    NotAProject,
    /// The file was saved by a newer version of the app, in a format this
    /// version doesn't know.
    TooNew {
        /// The file's format version.
        version: u32,
    },
    /// The file is a project but parts of it are damaged or missing.
    Damaged(String),
    /// The file says it is larger than any project could be.
    TooLarge,
    /// Saving was stopped because the saved project wouldn't open again
    /// (or an edit couldn't be stored): writing it would have lost work.
    /// The previous save is untouched.
    WouldNotReopen(String),
    /// The file was changed by somebody else since it was last read or
    /// saved here, so it wasn't replaced ([`save_over`]).
    ChangedOnDisk,
    /// The file couldn't be read or written.
    Io {
        /// What was being done ("read", "write"), in English: shown
        /// through `tr`.
        action: &'static str,
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject => f.write_str(tr("it isn't a project file")),
            Self::TooNew { version } => f.write_str(&trf!(
                "it was saved by a newer version of the app (file format {}; this version \
                 reads up to {}). Update the app to open it",
                version,
                FORMAT_VERSION
            )),
            Self::Damaged(why) => f.write_str(&trf!("the file is damaged: {}", why)),
            Self::TooLarge => {
                f.write_str(tr("the file is damaged: it claims to be impossibly large"))
            }
            Self::ChangedOnDisk => f.write_str(tr(
                "the file was changed by something else since you opened or saved it",
            )),
            Self::WouldNotReopen(why) => f.write_str(&trf!(
                "it wasn't saved, because the saved copy wouldn't open again ({}). Your \
                 previous save is untouched; please report this so it can be fixed",
                why
            )),
            Self::Io {
                action,
                path,
                source,
            } => f.write_str(&trf!(
                "couldn't {} {}: {}",
                tr(action),
                path.display(),
                source
            )),
        }
    }
}

impl std::error::Error for ProjectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// The project file's bytes for `document`, checked by reading them back
/// with the same loader that opens projects: bytes that wouldn't open
/// again are never handed out, so a save can't silently lose a project.
pub fn to_bytes(document: &Document) -> Result<Vec<u8>, ProjectError> {
    let (bytes, tiles) = encode(document)?;
    match read_back(&bytes, Some(&tiles)) {
        Ok((_, notes)) if notes.is_empty() => Ok(bytes),
        // It would open, but without something it holds.
        Ok((_, notes)) => Err(ProjectError::WouldNotReopen(notes.join(" "))),
        Err(why) => Err(ProjectError::WouldNotReopen(why.to_string())),
    }
}

/// How many recorded edits each object holds.
fn edit_counts(document: &Document) -> usize {
    let scene = document.scene();
    scene
        .walk()
        .iter()
        .filter_map(|(id, _)| scene.object(*id))
        .map(|o| o.stack.operation_count())
        .sum()
}

/// The project file's bytes for `document`, unchecked, and the painted
/// tiles in them.
fn encode(document: &Document) -> Result<(Vec<u8>, v115::Tiles), ProjectError> {
    let mut model = v43::ProjectV43::from_document(document);
    let own = model
        .paint
        .as_mut()
        .map(v115::take_tiles)
        .unwrap_or_default();
    let history = v120::history_of(document, own.len());
    let (history, kept) = history.map_or((None, Vec::new()), |(h, kept)| (Some(h), kept));
    model.history = history;
    let tiles = v115::Tiles { own, kept };
    let stored: usize = model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .objects
        .iter()
        .flat_map(|o| o.layers.iter())
        .map(|l| l.operations.len())
        .sum();
    if stored != edit_counts(document) {
        return Err(ProjectError::WouldNotReopen(
            tr("an edit of a kind this version can't store yet").into(),
        ));
    }
    let encoded = v43::encode(&model)
        .map_err(|e| ProjectError::Damaged(trf!("the scene couldn't be encoded ({})", e)))?;
    let body = zstd::bulk::compress(&encoded, ZSTD_LEVEL)
        .map_err(|e| ProjectError::Damaged(trf!("the scene couldn't be compressed ({})", e)))?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + body.len());
    bytes.extend_from_slice(&SIGNATURE);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&FLAG_ZSTD.to_le_bytes());
    bytes.extend_from_slice(&(body.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&body);
    v115::write_tiles(&tiles, &mut bytes);
    Ok((bytes, tiles))
}

/// Reads a little-endian number from `bytes` at `at`.
fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at + N)?.try_into().ok()
}

/// The document a project file's bytes hold.
pub fn from_bytes(bytes: &[u8]) -> Result<Document, ProjectError> {
    from_bytes_noting(bytes).map(|(document, _)| document)
}

/// The document a project file's bytes hold, and what was left out so
/// the rest could open, in plain words for the person opening it (each a
/// sentence without its full stop): a modifier that reads an object of a
/// kind it can't read is taken off.
pub fn from_bytes_noting(bytes: &[u8]) -> Result<(Document, Vec<String>), ProjectError> {
    read_back(bytes, None)
}

/// What a project file's header says.
struct Header {
    version: u32,
    flags: u32,
    /// How long the body is, in bytes.
    length: u64,
}

/// Reads and checks the header `bytes` start with, of a file (or as much
/// of it as there is) that says it holds `size` bytes in all.
fn header_of(bytes: &[u8], size: u64) -> Result<Header, ProjectError> {
    if bytes.len() < SIGNATURE.len() || bytes[..SIGNATURE.len()] != SIGNATURE {
        return Err(ProjectError::NotAProject);
    }
    let header = |what| ProjectError::Damaged(trf!("its header is cut short ({})", tr(what)));
    let version = u32::from_le_bytes(number(bytes, 4).ok_or_else(|| header(text!("version")))?);
    let flags = u32::from_le_bytes(number(bytes, 8).ok_or_else(|| header(text!("flags")))?);
    let length = u64::from_le_bytes(number(bytes, 12).ok_or_else(|| header(text!("length")))?);
    match version {
        0 => return Err(ProjectError::Damaged(tr("its format version is 0").into())),
        1..=FORMAT_VERSION => {}
        newer => return Err(ProjectError::TooNew { version: newer }),
    }
    if flags & !KNOWN_FLAGS != 0 {
        // Flags this version doesn't know mean a newer writer.
        return Err(ProjectError::TooNew { version });
    }
    if length > MAX_BODY {
        return Err(ProjectError::TooLarge);
    }
    // From version 115 the painted tiles come after the body.
    let there = size.saturating_sub(HEADER_LEN as u64);
    if there < length || (there > length && version < v115::FIRST) {
        return Err(ProjectError::Damaged(trf!(
            "it should hold {} bytes of scene but holds {}; it may be cut short",
            length,
            there
        )));
    }
    Ok(Header {
        version,
        flags,
        length,
    })
}

/// [`from_bytes_noting`]; `made_from` are the painted tiles the bytes
/// were just made from, when checking a save (see [`v115::read_tiles`]).
fn read_back(
    bytes: &[u8],
    made_from: Option<&v115::Tiles>,
) -> Result<(Document, Vec<String>), ProjectError> {
    let mut notes = Vec::new();
    let Header {
        version,
        flags,
        length,
    } = header_of(bytes, bytes.len() as u64)?;
    let (body, tiles) = bytes[HEADER_LEN.min(bytes.len())..].split_at(length as usize);
    let unpacked;
    let encoded = if flags & FLAG_ZSTD != 0 {
        unpacked = unpack(body)?;
        unpacked.as_slice()
    } else {
        body
    };
    // Older versions are read with their own model (decision 0031).
    let document = match version {
        1 => decode::<v1::OperationV1>(encoded),
        2 => decode::<v2::OperationV2>(encoded),
        3 => decode::<v3::OperationV3>(encoded),
        4 => decode::<v4::OperationV4>(encoded),
        5 => decode_entries::<v5::EntryV5>(encoded),
        6 => decode_entries::<v6::EntryV6>(encoded),
        7 => decode_entries::<v7::EntryV7>(encoded),
        8 => decode_entries::<v8::EntryV8>(encoded),
        9 => decode_entries::<v9::EntryV9>(encoded),
        10 => decode_entries::<v10::EntryV10>(encoded),
        11 => decode_entries::<v11::EntryV11>(encoded),
        12 => decode_instances::<v12::EntryV12>(encoded),
        13 => decode_instances::<v13::EntryV13>(encoded),
        14 => decode_instances::<v14::EntryV14>(encoded),
        15 => decode_instances::<v15::EntryV15>(encoded),
        16 => decode_places::<v15::EntryV15>(encoded),
        17 => decode_places::<v17::EntryV17>(encoded),
        18 => decode_materials(encoded),
        19 => decode_targets(encoded),
        20 => decode_collisions::<v18::EntryV18>(encoded),
        21 => decode_collisions::<v21::EntryV21>(encoded),
        22 => decode_collisions::<v22::EntryV22>(encoded),
        23 => decode_collisions::<v23::EntryV23>(encoded),
        24 => decode_collisions::<v24::EntryV24>(encoded),
        25 => decode_mirrors::<v24::EntryV24>(encoded),
        26 => decode_mirrors::<v26::EntryV26>(encoded),
        27 => decode_names::<v26::EntryV26>(encoded),
        28 => decode_names::<v28::EntryV28>(encoded),
        29 => decode_names::<v29::EntryV29>(encoded),
        30 => decode_names::<v30::EntryV30>(encoded),
        31 => decode_texture::<v31::EntryV31>(encoded),
        32 => decode_texture::<v32::EntryV32>(encoded),
        33 => decode_trim::<v33::EntryV33>(encoded),
        34 => decode_trim::<v34::EntryV34>(encoded),
        35 => decode_mending::<v35::EntryV35>(encoded),
        36 => decode_mending::<v36::EntryV36>(encoded),
        37 => decode_mending::<v37::EntryV37>(encoded),
        38 => decode_snapshots::<v38::EntryV38>(encoded),
        39 => decode_development(encoded),
        40 => decode_booleans(encoded),
        41 | 42 => decode_curves(encoded),
        _ => decode_modifiers(encoded, (tiles, made_from), &mut notes),
    }?;
    // Older parts of the file hold curves and cages as empty groups, and
    // let what names one through until a later part gives it back: now
    // that everything is in, check it all.
    document
        .check_opened()
        .map_err(|why| ProjectError::Damaged(why.to_string()))?;
    Ok((document, notes))
}

/// The document a body of version 39 (the development format, decision
/// 0126) holds.
fn decode_development(encoded: &[u8]) -> Result<Document, ProjectError> {
    let model = crate::limits::within_budget(|| v39::decode(encoded))
        .map_err(|e| ProjectError::Damaged(trf!("its scene can't be read ({})", e)))?;
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 40 (the development format with
/// booleans, decision 0135) holds.
fn decode_booleans(encoded: &[u8]) -> Result<Document, ProjectError> {
    let model = crate::limits::within_budget(|| v40::decode(encoded))
        .map_err(|e| ProjectError::Damaged(trf!("its scene can't be read ({})", e)))?;
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 41 (the development format with
/// curves, decision 0138) or 42 (with improved bevels, decision 0141)
/// holds.
fn decode_curves(encoded: &[u8]) -> Result<Document, ProjectError> {
    let model = crate::limits::within_budget(|| v41::decode(encoded))
        .map_err(|e| ProjectError::Damaged(trf!("its scene can't be read ({})", e)))?;
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 43 (the development format with the
/// modifier stack, decision 0142) or later holds, with the painted
/// `tiles` after it and what they were made from (see [`read_back`]).
fn decode_modifiers(
    encoded: &[u8],
    (tiles, made_from): (&[u8], Option<&v115::Tiles>),
    notes: &mut Vec<String>,
) -> Result<Document, ProjectError> {
    let mut model = crate::limits::within_budget(|| v43::decode(encoded))
        .map_err(|e| ProjectError::Damaged(trf!("its scene can't be read ({})", e)))?;
    let kept_from = model
        .history
        .as_ref()
        .map_or(usize::MAX, |h| h.tiles_from as usize);
    let tiles = v115::read_tiles(tiles, kept_from, made_from).map_err(ProjectError::Damaged)?;
    if let Some(paint) = &mut model.paint {
        v115::put_back(paint, &tiles.own).map_err(ProjectError::Damaged)?;
    }
    let history = model.history.take();
    let tips = v122::tips_from(std::mem::replace(
        &mut model.tips,
        crate::limits::Bounded::new(),
    ))
    .and_then(|tips| {
        let none = crate::limits::Bounded::new();
        tips.with_pictures(std::mem::replace(&mut model.pictures, none))
    })
    .map_err(ProjectError::Damaged)?;
    let kept = tiles.kept;
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    let document = model
        .into_document_with(&tips, notes)
        .map_err(ProjectError::Damaged)?;
    v120::with_history(
        document,
        history,
        kept_from.min(u32::MAX as usize) as u32,
        &kept,
        &tips,
    )
    .map_err(ProjectError::Damaged)
}

/// The document a body of version 18 or later holds.
fn decode_materials(encoded: &[u8]) -> Result<Document, ProjectError> {
    let (model, rest): (v18::ProjectV18, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 16 or later holds, its recorded edits
/// read as `E`.
fn decode_places<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v16::ProjectWithPlaces<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 19 or later holds.
fn decode_targets(encoded: &[u8]) -> Result<Document, ProjectError> {
    let (model, rest): (v19::ProjectV19, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 20 or later holds, its recorded edits
/// read as `E`.
fn decode_collisions<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v20::ProjectV20<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 25 or later holds, its recorded edits
/// read as `E`.
fn decode_mirrors<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v25::ProjectV25<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 27 or later holds, its recorded edits
/// read as `E`.
fn decode_names<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v27::ProjectV27<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Reads version 31 and later: version 27's model with edits stored as
/// `E`, and the texture settings.
fn decode_texture<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v31::ProjectV31<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Reads version 33 and later: version 31's model with edits stored as
/// `E`, and the trim sheet.
fn decode_trim<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v33::ProjectV33<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Reads version 35 and later: version 33's model with edits stored as
/// `E`, and the mending settings.
fn decode_mending<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v35::ProjectV35<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Reads version 38 and later: version 35's model with edits stored as
/// `E`, and the layout snapshots.
fn decode_snapshots<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v38::ProjectV38<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .project
        .places
        .project
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Why a body couldn't be read: a limit, or damage.
fn unreadable(error: postcard::Error) -> ProjectError {
    if crate::limits::limit_hit() {
        ProjectError::Damaged(tr(crate::limits::TOO_MUCH).into())
    } else {
        ProjectError::Damaged(trf!("the scene can't be read ({})", error))
    }
}

/// The document a body of version 5 or later holds, its recorded edits
/// read as `E`.
fn decode_entries<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v5::ProjectWith<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document a body of version 12 or later holds (with instances), its
/// recorded edits read as `E`.
fn decode_instances<E>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    E: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v12::ProjectWithInstances<E>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model
        .project
        .check_limits()
        .map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// The document an unpacked body holds, read with the model for
/// operations of type `Op`.
fn decode<Op>(encoded: &[u8]) -> Result<Document, ProjectError>
where
    Op: v1::FileOperation + serde::de::DeserializeOwned,
{
    let (model, rest): (v1::ProjectFile<Op>, &[u8]) =
        crate::limits::within_budget(|| postcard::take_from_bytes(encoded)).map_err(unreadable)?;
    if !rest.is_empty() {
        return Err(ProjectError::Damaged(
            tr("there is unexpected data after the scene").into(),
        ));
    }
    model.check_limits().map_err(ProjectError::Damaged)?;
    model.into_document().map_err(ProjectError::Damaged)
}

/// Unpacks a zstd body, refusing to unpack more than [`MAX_BODY`] bytes.
/// A body that says up front it is larger is refused without unpacking.
fn unpack(body: &[u8]) -> Result<Vec<u8>, ProjectError> {
    if let Ok(Some(size)) = zstd::zstd_safe::get_frame_content_size(body)
        && size > MAX_BODY
    {
        return Err(ProjectError::TooLarge);
    }
    let decoder = zstd::stream::read::Decoder::new(body)
        .map_err(|e| ProjectError::Damaged(trf!("the scene can't be unpacked ({})", e)))?;
    let mut out = Vec::new();
    decoder
        .take(MAX_BODY + 1)
        .read_to_end(&mut out)
        .map_err(|e| ProjectError::Damaged(trf!("the scene can't be unpacked ({})", e)))?;
    if out.len() as u64 > MAX_BODY {
        return Err(ProjectError::TooLarge);
    }
    Ok(out)
}

/// The backup kept of the previous save: `name.avtl.bak`.
pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

/// `path` with `suffix` added to the file name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Saves `document` to `path`, safely:
///
/// 1. The project's bytes are checked to open again (see [`to_bytes`]).
///    If they wouldn't, nothing is replaced; the bytes go to
///    `name.avtl.unreadable` for a bug report, and saving fails.
/// 2. They are written to a new, uniquely named temporary file beside
///    the project (never one that already exists, so a planted link
///    can't redirect the write) and read back to check they arrived
///    whole.
/// 3. The previous save, if any, becomes `name.avtl.bak` the same way.
/// 4. The temporary file replaces the project in one step.
///
/// So a crash, a full disk or a bug never leaves a half-written or
/// unreadable project: the old file stays as it was until the new one is
/// complete and known to open.
pub fn save(path: &Path, document: &Document) -> Result<(), ProjectError> {
    save_over(path, document, None)
}

/// [`save`], but only while the file at `path` still is as `known` says it
/// was when last read or saved here: otherwise nothing is touched, and
/// [`ProjectError::ChangedOnDisk`] says so. Looked at before the work, so
/// the answer comes at once, and again just before the file is replaced.
pub fn save_over(
    path: &Path,
    document: &Document,
    known: Option<&crate::on_disk::OnDisk>,
) -> Result<(), ProjectError> {
    let unchanged = || match known {
        Some(known) if known.changed(path) => Err(ProjectError::ChangedOnDisk),
        _ => Ok(()),
    };
    unchanged()?;
    let io = |action, path: &Path| {
        let path = path.to_path_buf();
        move |source| ProjectError::Io {
            action,
            path,
            source,
        }
    };
    let bytes = match to_bytes(document) {
        Ok(bytes) => bytes,
        Err(error @ ProjectError::WouldNotReopen(_)) => {
            if let Ok((raw, _)) = encode(document) {
                let _ = safe_write(&with_suffix(path, ".unreadable"), &raw);
            }
            return Err(error);
        }
        Err(other) => return Err(other),
    };
    unchanged()?;
    if path.exists() {
        safe_copy(path, &backup_path(path)).map_err(io(text!("keep a backup of"), path))?;
    }
    safe_write(path, &bytes).map_err(io(text!("write"), path))
}

/// Writes `bytes` to `path` without ever writing through a file or link
/// already at a temporary name: a new, uniquely named temporary file
/// beside it is created (refusing one that exists), written, synced, read
/// back, and then renamed over `path` in one step. Renaming replaces a
/// link at `path` itself rather than the file it points to. Every save,
/// backup and copy goes through here.
pub fn safe_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    safely(path, &mut || Ok(bytes))
}

/// Copies the file at `from` to `to` as [`safe_write`] writes one, a
/// piece at a time: a project with much paint in it is large.
fn safe_copy(from: &Path, to: &Path) -> std::io::Result<()> {
    safely(to, &mut || {
        std::fs::File::open(from).map(std::io::BufReader::new)
    })
}

/// Whether `a` and `b` hold the same bytes, read a piece at a time.
fn same_bytes(mut a: impl std::io::BufRead, mut b: impl std::io::BufRead) -> std::io::Result<bool> {
    loop {
        let (x, y) = (a.fill_buf()?, b.fill_buf()?);
        let n = x.len().min(y.len());
        if n == 0 {
            return Ok(x.is_empty() && y.is_empty());
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
        a.consume(n);
        b.consume(n);
    }
}

/// [`safe_write`], of what `contents` reads, which is asked for twice: to
/// write it, and to check what was written.
fn safely<R: std::io::BufRead>(
    path: &Path,
    contents: &mut dyn FnMut() -> std::io::Result<R>,
) -> std::io::Result<()> {
    let temporary = unique_temporary(path)?;
    let result = (|| {
        {
            let mut file = std::fs::File::options()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            std::io::copy(&mut contents()?, &mut file)?;
            file.sync_all()?;
        }
        let written = std::fs::File::open(&temporary)?;
        let written = std::io::BufReader::with_capacity(1 << 20, written);
        if !same_bytes(contents()?, written)? {
            return Err(std::io::Error::other(tr(
                "the saved file didn't read back the same; the disk may be failing",
            )));
        }
        std::fs::rename(&temporary, path)?;
        sync_folder(path);
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// A temporary file name beside `path` that doesn't exist yet.
fn unique_temporary(path: &Path) -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    for _ in 0..100 {
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let candidate = with_suffix(path, &format!(".{}-{nanos:x}-{n}.tmp", std::process::id()));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return Ok(candidate);
        }
    }
    Err(std::io::Error::other(tr(
        "couldn't find a free temporary file name",
    )))
}

/// Makes a rename in `path`'s folder reach the disk, where the system
/// allows it (Linux and macOS; Windows has no such step).
fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent()
        && let Ok(dir) = std::fs::File::open(if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        })
    {
        let _ = dir.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Opens the project at `path`.
pub fn open(path: &Path) -> Result<Document, ProjectError> {
    open_noting(path).map(|(document, _)| document)
}

/// [`open`], with what was left out so the rest could open
/// ([`from_bytes_noting`]).
pub fn open_noting(path: &Path) -> Result<(Document, Vec<String>), ProjectError> {
    let io = |source| ProjectError::Io {
        action: text!("read"),
        path: path.to_path_buf(),
        source,
    };
    let size = std::fs::metadata(path).map_err(io)?.len();
    // A file that isn't a project, or whose header makes no sense for its
    // size, is refused before the rest of it is read into memory.
    let mut start = Vec::with_capacity(HEADER_LEN);
    std::fs::File::open(path)
        .and_then(|f| f.take(HEADER_LEN as u64).read_to_end(&mut start))
        .map_err(io)?;
    header_of(&start, size)?;
    let bytes = std::fs::read(path).map_err(io)?;
    from_bytes_noting(&bytes)
}

#[cfg(test)]
mod stand_in_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod v100_tests;
#[cfg(test)]
mod v101_tests;
#[cfg(test)]
mod v102_tests;
#[cfg(test)]
mod v103_tests;
#[cfg(test)]
mod v104_tests;
#[cfg(test)]
mod v105_tests;
#[cfg(test)]
mod v106_tests;
#[cfg(test)]
mod v107_tests;
#[cfg(test)]
mod v108_tests;
#[cfg(test)]
mod v109_tests;
#[cfg(test)]
mod v110_tests;
#[cfg(test)]
mod v111_tests;
#[cfg(test)]
mod v112_tests;
#[cfg(test)]
mod v113_tests;
#[cfg(test)]
mod v114_tests;
#[cfg(test)]
mod v115_tests;
#[cfg(test)]
mod v116_tests;
#[cfg(test)]
mod v117_tests;
#[cfg(test)]
mod v118_tests;
#[cfg(test)]
mod v119_tests;
#[cfg(test)]
mod v120_tests;
#[cfg(test)]
mod v121_tests;
#[cfg(test)]
mod v122_tests;
#[cfg(test)]
mod v123_tests;
#[cfg(test)]
mod v124_tests;
#[cfg(test)]
mod v125_tests;
#[cfg(test)]
mod v126_tests;
#[cfg(test)]
mod v127_tests;
#[cfg(test)]
mod v40_tests;
#[cfg(test)]
mod v41_tests;
#[cfg(test)]
mod v42_tests;
#[cfg(test)]
mod v43_tests;
#[cfg(test)]
mod v44_tests;
#[cfg(test)]
mod v45_tests;
#[cfg(test)]
mod v46_tests;
#[cfg(test)]
mod v47_tests;
#[cfg(test)]
mod v48_tests;
#[cfg(test)]
mod v49_tests;
#[cfg(test)]
mod v50_tests;
#[cfg(test)]
mod v51_tests;
#[cfg(test)]
mod v52_tests;
#[cfg(test)]
mod v53_tests;
#[cfg(test)]
mod v54_tests;
#[cfg(test)]
mod v55_tests;
#[cfg(test)]
mod v56_tests;
#[cfg(test)]
mod v57_tests;
#[cfg(test)]
mod v58_tests;
#[cfg(test)]
mod v59_tests;
#[cfg(test)]
mod v60_tests;
#[cfg(test)]
mod v61_tests;
#[cfg(test)]
mod v62_tests;
#[cfg(test)]
mod v63_tests;
#[cfg(test)]
mod v64_tests;
#[cfg(test)]
mod v65_tests;
#[cfg(test)]
mod v66_tests;
#[cfg(test)]
mod v67_tests;
#[cfg(test)]
mod v68_tests;
#[cfg(test)]
mod v69_tests;
#[cfg(test)]
mod v70_tests;
#[cfg(test)]
mod v71_tests;
#[cfg(test)]
mod v72_tests;
#[cfg(test)]
mod v73_tests;
#[cfg(test)]
mod v74_tests;
#[cfg(test)]
mod v75_tests;
#[cfg(test)]
mod v76_tests;
#[cfg(test)]
mod v77_tests;
#[cfg(test)]
mod v78_tests;
#[cfg(test)]
mod v79_tests;
#[cfg(test)]
mod v80_tests;
#[cfg(test)]
mod v81_tests;
#[cfg(test)]
mod v82_tests;
#[cfg(test)]
mod v83_tests;
#[cfg(test)]
mod v84_tests;
#[cfg(test)]
mod v85_tests;
#[cfg(test)]
mod v86_tests;
#[cfg(test)]
mod v87_tests;
#[cfg(test)]
mod v88_tests;
#[cfg(test)]
mod v89_tests;
#[cfg(test)]
mod v90_tests;
#[cfg(test)]
mod v91_tests;
#[cfg(test)]
mod v92_tests;
#[cfg(test)]
mod v93_tests;
#[cfg(test)]
mod v94_tests;
#[cfg(test)]
mod v95_tests;
#[cfg(test)]
mod v96_tests;
#[cfg(test)]
mod v97_tests;
#[cfg(test)]
pub(crate) mod v98_tests;
#[cfg(test)]
mod v99_tests;
