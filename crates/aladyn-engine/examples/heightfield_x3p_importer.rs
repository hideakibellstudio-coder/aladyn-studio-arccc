use md5::{Digest, Md5};
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::read::ZipFile;
use zip::{CompressionMethod, ZipArchive};

const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 128;
const MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 4 * 1024;
const MAX_GRID_SAMPLES: usize = 4_194_304;
const MAX_GRID_EDGE: usize = 2048;
const MAX_POINT_DATA_BYTES: u64 = (MAX_GRID_SAMPLES as u64) * 8;
const MAX_NORMALIZED_GRID_BYTES: u64 = 128 * 1024 * 1024;
const GRID_FORMAT_HEADER: &[u8] = b"ALADYN_HEIGHT_GRID_CSV_V1\n";
const GRID_FORMAT_ID: &str = "aladyn-height-grid-csv-v1";

#[derive(Debug, Clone)]
struct ImportArgs {
    session_dir: PathBuf,
    input: String,
    grid: String,
    metadata: String,
    profile_window_id: String,
    delay_after_pen_up_ms: f64,
    coordinate_frame_id: String,
    reference_plane_id: String,
    reference_plane_z_um: f64,
    registration_uncertainty_xy_um: f64,
}

#[derive(Debug, Clone)]
struct Axis {
    axis_type: String,
    data_type: String,
    increment: f64,
    offset: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZCoordinateEncoding {
    DimensionalMetres,
    DimensionlessScaled,
}

impl ZCoordinateEncoding {
    fn as_str(self) -> &'static str {
        match self {
            Self::DimensionalMetres => "dimensional-metres",
            Self::DimensionlessScaled => "dimensionless-scaled",
        }
    }
}

#[derive(Debug, Clone)]
struct X3pHeader {
    revision: String,
    feature_type: String,
    x: Axis,
    y: Axis,
    z: Axis,
    z_encoding: ZCoordinateEncoding,
    width: usize,
    height: usize,
    point_data_path: String,
    point_data_md5: String,
    main_xml_md5: String,
    origin_label: Option<String>,
    auxiliary_entries: Vec<String>,
}

#[derive(Debug, Clone)]
struct GridSummary {
    width: usize,
    height: usize,
    spacing_x_mm: f64,
    spacing_y_mm: f64,
    origin_x_mm: f64,
    origin_y_mm: f64,
    mean_height_um: f64,
    max_height_um: f64,
    valid_samples: usize,
    missing_samples: usize,
    grid_sha256: String,
}

fn parse_args() -> Result<ImportArgs, String> {
    let mut values = BTreeMap::<String, String>::new();
    let mut args = env::args().skip(1);
    while let Some(key) = args.next() {
        if !key.starts_with("--") {
            return Err(format!(
                "unexpected argument '{key}'; expected --name value"
            ));
        }
        let name = key.trim_start_matches("--").to_string();
        if name.is_empty() {
            return Err("empty argument name".to_string());
        }
        let value = args
            .next()
            .ok_or_else(|| format!("missing value for --{name}"))?;
        if value.starts_with("--") {
            return Err(format!("missing value for --{name}"));
        }
        if values.insert(name.clone(), value).is_some() {
            return Err(format!("duplicate argument --{name}"));
        }
    }

    let take = |map: &mut BTreeMap<String, String>, name: &str| {
        map.remove(name)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| format!("required argument --{name} is missing or empty"))
    };
    let session_dir = PathBuf::from(take(&mut values, "session-dir")?);
    let input = take(&mut values, "input")?;
    let grid = take(&mut values, "grid")?;
    let metadata = take(&mut values, "metadata")?;
    let profile_window_id = take(&mut values, "profile-window-id")?;
    let delay_after_pen_up_ms = parse_finite(
        &take(&mut values, "delay-after-pen-up-ms")?,
        "delay-after-pen-up-ms",
    )?;
    let coordinate_frame_id = take(&mut values, "coordinate-frame-id")?;
    let reference_plane_id = take(&mut values, "reference-plane-id")?;
    let reference_plane_z_um = parse_finite(
        &take(&mut values, "reference-plane-z-um")?,
        "reference-plane-z-um",
    )?;
    let registration_uncertainty_xy_um = parse_finite(
        &take(&mut values, "registration-uncertainty-xy-um")?,
        "registration-uncertainty-xy-um",
    )?;

    if let Some(name) = values.keys().next() {
        return Err(format!("unknown argument --{name}"));
    }
    if delay_after_pen_up_ms < 0.0 {
        return Err("--delay-after-pen-up-ms cannot be negative".to_string());
    }
    if registration_uncertainty_xy_um < 0.0 {
        return Err("--registration-uncertainty-xy-um cannot be negative".to_string());
    }

    Ok(ImportArgs {
        session_dir,
        input,
        grid,
        metadata,
        profile_window_id,
        delay_after_pen_up_ms,
        coordinate_frame_id,
        reference_plane_id,
        reference_plane_z_um,
        registration_uncertainty_xy_um,
    })
}

fn print_usage() {
    eprintln!(
        "Usage:\n\
         cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_x3p_importer -- \\\n\
         --session-dir <existing-session-folder> --input <relative-native.x3p> \\\n\
         --grid <relative-output-grid.csv> --metadata <relative-output-scan.json> \\\n\
         --profile-window-id <fixed-window-id> --delay-after-pen-up-ms <milliseconds> \\\n\
         --coordinate-frame-id <instrument-fixture-frame> --reference-plane-id <measured-plane-id> \\\n\
         --reference-plane-z-um <measured-absolute-Z-in-micrometers> \\\n\
         --registration-uncertainty-xy-um <measured-bound>\n\n\
         All paths are relative to an existing session folder. The original X3P is never changed."
    );
}

fn parse_finite(value: &str, label: &str) -> Result<f64, String> {
    let parsed = value
        .parse::<f64>()
        .map_err(|e| format!("{label} is not a valid number: {e}"))?;
    if !parsed.is_finite() {
        return Err(format!("{label} must be finite"));
    }
    Ok(parsed)
}

fn safe_relative_path(value: &str, label: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(format!("{label} must be a non-empty relative path"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            _ => {
                return Err(format!(
                    "{label} cannot contain root, prefix, current-directory or parent traversal components"
                ))
            }
        }
    }
    Ok(path.to_path_buf())
}

fn resolve_existing_session_file(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = safe_relative_path(relative, "input path")?;
    let mut current = base.to_path_buf();
    for component in rel.components() {
        let Component::Normal(part) = component else {
            unreachable!()
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|e| format!("cannot inspect input path {}: {e}", current.display()))?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "input path cannot contain symlinks or reparse points: {}",
                current.display()
            ));
        }
    }
    let resolved = current
        .canonicalize()
        .map_err(|e| format!("cannot resolve input file {}: {e}", current.display()))?;
    if !resolved.starts_with(base) {
        return Err("input path resolves outside the session directory".to_string());
    }
    if !resolved.is_file() {
        return Err("input path must identify a regular file".to_string());
    }
    Ok(resolved)
}

fn prepare_new_session_output(base: &Path, relative: &str, label: &str) -> Result<PathBuf, String> {
    let rel = safe_relative_path(relative, label)?;
    let output = base.join(&rel);
    let parent_components = rel
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.components().collect::<Vec<_>>())
        .unwrap_or_default();
    let mut current_parent = base.to_path_buf();
    for component in parent_components {
        let Component::Normal(part) = component else {
            unreachable!()
        };
        current_parent.push(part);
        let metadata = fs::symlink_metadata(&current_parent).map_err(|e| {
            format!(
                "{label} parent directory must already exist: {} ({e})",
                current_parent.display()
            )
        })?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "{label} cannot use a symlink/reparse-point parent: {}",
                current_parent.display()
            ));
        }
        if !metadata.is_dir() {
            return Err(format!(
                "{label} parent component is not a directory: {}",
                current_parent.display()
            ));
        }
    }
    let parent = output
        .parent()
        .ok_or_else(|| format!("{label} has no parent directory"))?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|e| format!("{label} parent directory must already exist: {e}"))?;
    if !canonical_parent.starts_with(base) {
        return Err(format!(
            "{label} parent resolves outside the session directory"
        ));
    }
    let name = output
        .file_name()
        .ok_or_else(|| format!("{label} must identify a file"))?;
    let resolved = canonical_parent.join(name);
    if fs::symlink_metadata(&resolved).is_ok() {
        return Err(format!("{label} already exists; refusing to overwrite it"));
    }
    Ok(resolved)
}

fn relative_forward_slashes(value: &str) -> String {
    value.replace('\\', "/")
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("cannot open native X3P for SHA-256: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|e| format!("cannot hash native X3P: {e}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn md5_hex(bytes: &[u8]) -> String {
    format!("{:x}", Md5::digest(bytes))
}

fn normalize_checksum_manifest(bytes: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "md5checksum.hex must be UTF-8/ASCII text".to_string())?;
    let mut fields = text.split_whitespace();
    let digest = fields
        .next()
        .ok_or_else(|| "md5checksum.hex is empty".to_string())?
        .to_ascii_lowercase();
    if digest.len() != 32 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("md5checksum.hex must begin with a 32-character MD5 digest".to_string());
    }
    if let Some(filename) = fields.next() {
        let filename = filename.trim_start_matches('*');
        if filename != "main.xml" {
            return Err(
                "md5checksum.hex manifest filename, when present, must be main.xml".to_string(),
            );
        }
        if fields.next().is_some() {
            return Err("md5checksum.hex contains unexpected trailing fields".to_string());
        }
    }
    Ok(digest)
}

fn zip_file_supported(file: &ZipFile<'_, File>, label: &str) -> Result<(), String> {
    if file.is_symlink() {
        return Err(format!("X3P archive entry '{label}' is a symbolic link"));
    }
    if file.encrypted() {
        return Err(format!("X3P archive entry '{label}' is encrypted"));
    }
    if file.is_dir() {
        return Ok(());
    }
    match file.compression() {
        CompressionMethod::Stored | CompressionMethod::Deflated => Ok(()),
        method => Err(format!(
            "X3P archive entry '{label}' uses unsupported compression method {method:?}"
        )),
    }
}

fn validate_archive(archive: &mut ZipArchive<File>) -> Result<BTreeSet<String>, String> {
    if archive.len() == 0 || archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(format!(
            "X3P archive entry count must be between 1 and {MAX_ARCHIVE_ENTRIES}"
        ));
    }
    let mut names = BTreeSet::new();
    let mut total_uncompressed = 0u64;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|e| format!("cannot inspect X3P ZIP entry {index}: {e}"))?;
        let name = file
            .name()
            .map_err(|e| format!("X3P ZIP entry {index} has an invalid name: {e}"))?
            .to_string();
        if file.enclosed_name().is_none() {
            return Err(format!(
                "X3P archive entry '{name}' contains an unsafe or escaping path"
            ));
        }
        if !names.insert(name.clone()) {
            return Err(format!("X3P archive contains duplicate entry '{name}'"));
        }
        zip_file_supported(&file, &name)?;
        total_uncompressed = total_uncompressed
            .checked_add(file.size())
            .ok_or_else(|| "X3P archive uncompressed size overflowed".to_string())?;
        if total_uncompressed > MAX_TOTAL_UNCOMPRESSED_BYTES {
            return Err(
                "X3P archive exceeds the 256 MiB total uncompressed-size limit".to_string(),
            );
        }
    }
    for required in ["main.xml", "md5checksum.hex"] {
        if !names.contains(required) {
            return Err(format!("X3P archive must contain root-level '{required}'"));
        }
    }
    Ok(names)
}

fn read_small_entry(
    archive: &mut ZipArchive<File>,
    name: &str,
    maximum: u64,
) -> Result<Vec<u8>, String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|e| format!("X3P archive is missing '{name}': {e}"))?;
    if entry.size() > maximum {
        return Err(format!(
            "X3P archive entry '{name}' exceeds the {} byte limit",
            maximum
        ));
    }
    let expected = usize::try_from(entry.size())
        .map_err(|_| format!("X3P archive entry '{name}' is too large for this platform"))?;
    let mut bytes = Vec::with_capacity(expected);
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read X3P archive entry '{name}': {e}"))?;
    if bytes.len() != expected {
        return Err(format!(
            "X3P archive entry '{name}' size changed while reading"
        ));
    }
    Ok(bytes)
}

fn decode_xml_general_reference(
    reference: &quick_xml::events::BytesRef<'_>,
) -> Result<char, String> {
    if reference.is_char_ref() {
        return reference
            .resolve_char_ref()
            .map_err(|e| format!("invalid XML character reference: {e}"))?
            .ok_or_else(|| "XML character reference did not resolve".to_string());
    }
    match reference.as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "apos" => Ok('\''),
        "quot" => Ok('"'),
        name => Err(format!(
            "custom XML entity '&{name};' is unsupported; external/general entities are not expanded"
        )),
    }
}

fn parse_xml_fields(xml: &[u8]) -> Result<(BTreeMap<String, String>, bool, bool), String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    let mut stack: Vec<String> = Vec::new();
    let mut fields = BTreeMap::<String, String>::new();
    let mut saw_root = false;
    let mut rotation_present = false;
    let mut valid_points_present = false;
    let mut buffer = Vec::new();

    loop {
        match reader
            .read_event_into(&mut buffer)
            .map_err(|e| format!("main.xml is not well-formed XML: {e}"))?
        {
            Event::Start(event) => {
                let name = event.local_name().as_ref().to_string();
                if stack.is_empty() {
                    if name != "ISO5436_2" {
                        return Err("main.xml root element must be ISO5436_2".to_string());
                    }
                    saw_root = true;
                }
                if name == "Rotation" {
                    rotation_present = true;
                }
                if name == "ValidPointsLink" {
                    valid_points_present = true;
                }
                stack.push(name);
            }
            Event::Empty(event) => {
                let name = event.local_name().as_ref().to_string();
                if stack.is_empty() {
                    return Err("main.xml contains an empty document root".to_string());
                }
                let mut path = stack.iter().skip(1).cloned().collect::<Vec<_>>().join("/");
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(&name);
                fields.entry(path).or_default();
                if name == "Rotation" {
                    rotation_present = true;
                }
                if name == "ValidPointsLink" {
                    valid_points_present = true;
                }
            }
            Event::Text(event) => {
                if !stack.is_empty() {
                    let encoded = event.as_ref();
                    let text = unescape(encoded)
                        .map_err(|e| format!("main.xml contains invalid escaped text: {e}"))?;
                    let path = stack.iter().skip(1).cloned().collect::<Vec<_>>().join("/");
                    fields.entry(path).or_default().push_str(text.as_ref());
                }
            }
            Event::CData(event) => {
                if !stack.is_empty() {
                    let text = event.as_ref();
                    let path = stack.iter().skip(1).cloned().collect::<Vec<_>>().join("/");
                    fields.entry(path).or_default().push_str(text);
                }
            }
            Event::End(_) => {
                stack
                    .pop()
                    .ok_or_else(|| "main.xml has unbalanced closing elements".to_string())?;
            }
            Event::DocType(_) => {
                return Err("main.xml document type declarations are not supported".to_string());
            }
            Event::GeneralRef(reference) => {
                if stack.is_empty() {
                    return Err(
                        "XML character reference appears outside the document root".to_string()
                    );
                }
                let character = decode_xml_general_reference(&reference)?;
                let path = stack.iter().skip(1).cloned().collect::<Vec<_>>().join("/");
                fields.entry(path).or_default().push(character);
            }
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
        buffer.clear();
    }

    if !saw_root || !stack.is_empty() {
        return Err("main.xml has no complete ISO5436_2 document root".to_string());
    }
    Ok((fields, rotation_present, valid_points_present))
}

fn field<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    fields
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("main.xml is missing required element {key}"))
}

fn field_optional<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    fields
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

fn parse_xml_number(
    fields: &BTreeMap<String, String>,
    key: &str,
    empty_means_zero: bool,
) -> Result<f64, String> {
    let value = match fields.get(key) {
        Some(value) if value.trim().is_empty() && empty_means_zero => 0.0,
        Some(value) if !value.trim().is_empty() => parse_finite(value.trim(), key)?,
        Some(_) => return Err(format!("main.xml element {key} is empty")),
        None if empty_means_zero => 0.0,
        None => return Err(format!("main.xml is missing required element {key}")),
    };
    if !value.is_finite() {
        return Err(format!("main.xml element {key} must be finite"));
    }
    Ok(value)
}

fn parse_axis(
    fields: &BTreeMap<String, String>,
    axis: &str,
    empty_offset_means_zero: bool,
) -> Result<Axis, String> {
    let prefix = format!("Record1/Axes/C{axis}");
    let axis_type = field(fields, &format!("{prefix}/AxisType"))?.to_string();
    let data_type = field(fields, &format!("{prefix}/DataType"))?.to_string();
    let increment = parse_xml_number(fields, &format!("{prefix}/Increment"), false)?;
    let offset = parse_xml_number(
        fields,
        &format!("{prefix}/Offset"),
        axis == "Z" && empty_offset_means_zero,
    )?;
    if increment <= 0.0 {
        return Err(format!("axis {axis} Increment must be positive"));
    }
    Ok(Axis {
        axis_type,
        data_type,
        increment,
        offset,
    })
}

fn parse_header(
    xml: &[u8],
    checksum_file: &[u8],
    archive_names: &BTreeSet<String>,
) -> Result<X3pHeader, String> {
    let expected_xml_md5 = normalize_checksum_manifest(checksum_file)?;
    let actual_xml_md5 = md5_hex(xml);
    if actual_xml_md5 != expected_xml_md5 {
        return Err(format!(
            "main.xml MD5 mismatch: manifest {expected_xml_md5}, computed {actual_xml_md5}"
        ));
    }

    let (fields, rotation_present, valid_points_present) = parse_xml_fields(xml)?;
    if rotation_present {
        return Err(
            "X3P Rotation is not supported by importer V1; no transform is applied implicitly"
                .to_string(),
        );
    }
    if valid_points_present {
        return Err("X3P ValidPointsLink is not supported by importer V1; the packed validity mask is never ignored".to_string());
    }

    let revision = field(&fields, "Record1/Revision")?.to_string();
    let normalized_revision = revision
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect::<String>();
    let z_encoding = match normalized_revision.as_str() {
        // ISO 25178-72:2017 base format: absolute Z values are dimensional
        // coordinates in metres. The historical "ISO5436 - 2000" spelling
        // occurs in independent X3P fixtures and normalizes to this ID.
        "ISO54362000" => ZCoordinateEncoding::DimensionalMetres,
        // Amendment 1:2020: absolute coordinates are dimensionless and are
        // converted with the axis scale factor I_z and translation O_z.
        "ISO25178722017DAM1" => ZCoordinateEncoding::DimensionlessScaled,
        _ => {
            return Err(format!(
                "unsupported X3P Revision '{revision}'; importer V1 supports ISO 5436:2000 dimensional coordinates and ISO 25178-72:2017/DAM1 scaled coordinates only"
            ))
        }
    };
    let feature_type = field(&fields, "Record1/FeatureType")?.to_string();
    if feature_type != "SUR" {
        return Err(format!(
            "X3P FeatureType '{feature_type}' is unsupported; importer V1 accepts regular SUR surfaces only"
        ));
    }

    let x = parse_axis(&fields, "X", false)?;
    let y = parse_axis(&fields, "Y", false)?;
    let z = parse_axis(
        &fields,
        "Z",
        z_encoding == ZCoordinateEncoding::DimensionalMetres,
    )?;
    if x.axis_type != "I" || y.axis_type != "I" {
        return Err("importer V1 requires incremental X and Y axes (AxisType I)".to_string());
    }
    if z.axis_type != "A" {
        return Err("importer V1 requires an absolute Z axis (AxisType A)".to_string());
    }
    if z_encoding == ZCoordinateEncoding::DimensionalMetres && z.offset != 0.0 {
        return Err("legacy dimensional absolute-Z files with a non-zero Z Offset are not supported; their coordinate-origin semantics require separate verification".to_string());
    }
    if !matches!(x.data_type.as_str(), "F" | "D") || !matches!(y.data_type.as_str(), "F" | "D") {
        return Err("incremental X/Y axis DataType must be F or D in importer V1".to_string());
    }
    if !matches!(z.data_type.as_str(), "I" | "L" | "F" | "D") {
        return Err(format!("unsupported Z DataType '{}'", z.data_type));
    }

    // ISO X3P stores dimensional increment/offset values in metres. For an
    // absolute Z axis, stored values are dimensionless and Z = raw*Increment+Offset.
    // Some real legacy SUR files encode an empty CZ/Offset element; only that
    // empty Z offset is treated as zero for compatibility with sample-land.x3p.
    let width = field(&fields, "Record3/MatrixDimension/SizeX")?
        .parse::<usize>()
        .map_err(|e| format!("SizeX is not a positive integer: {e}"))?;
    let height = field(&fields, "Record3/MatrixDimension/SizeY")?
        .parse::<usize>()
        .map_err(|e| format!("SizeY is not a positive integer: {e}"))?;
    let size_z = field(&fields, "Record3/MatrixDimension/SizeZ")?
        .parse::<usize>()
        .map_err(|e| format!("SizeZ is not a positive integer: {e}"))?;
    if width < 2 || height < 2 || width > MAX_GRID_EDGE || height > MAX_GRID_EDGE {
        return Err(format!(
            "X3P dimensions must each be between 2 and {MAX_GRID_EDGE} samples"
        ));
    }
    let sample_count = width
        .checked_mul(height)
        .ok_or_else(|| "X3P sample count overflowed".to_string())?;
    if sample_count > MAX_GRID_SAMPLES {
        return Err(format!(
            "X3P grid exceeds the {MAX_GRID_SAMPLES} sample limit"
        ));
    }
    if size_z != 1 {
        return Err("importer V1 only supports single-height-field SUR data (SizeZ=1)".to_string());
    }

    let point_data_path = field(&fields, "Record3/DataLink/PointDataLink")?.to_string();
    validate_zip_member_reference(&point_data_path)?;
    if point_data_path == "main.xml" || point_data_path == "md5checksum.hex" {
        return Err("PointDataLink cannot refer to an X3P control file".to_string());
    }
    if !archive_names.contains(&point_data_path) {
        return Err(format!(
            "PointDataLink references missing X3P archive entry '{point_data_path}'"
        ));
    }
    let point_data_md5 =
        field(&fields, "Record3/DataLink/MD5ChecksumPointData")?.to_ascii_lowercase();
    if point_data_md5.len() != 32 || !point_data_md5.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("MD5ChecksumPointData must be a 32-character hexadecimal digest".to_string());
    }

    let origin_label = field_optional(&fields, "Record1/Axes/Origin").map(ToString::to_string);
    let mut auxiliary_entries = archive_names
        .iter()
        .filter(|name| {
            name.as_str() != "main.xml"
                && name.as_str() != "md5checksum.hex"
                && name.as_str() != point_data_path
        })
        .cloned()
        .collect::<Vec<_>>();
    auxiliary_entries.sort();

    Ok(X3pHeader {
        revision,
        feature_type,
        x,
        y,
        z,
        z_encoding,
        width,
        height,
        point_data_path,
        point_data_md5,
        main_xml_md5: actual_xml_md5,
        origin_label,
        auxiliary_entries,
    })
}

fn validate_zip_member_reference(value: &str) -> Result<(), String> {
    if value.is_empty() || value.contains('\\') {
        return Err("PointDataLink must be a non-empty ZIP path using forward slashes".to_string());
    }
    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("PointDataLink cannot be absolute or contain path traversal".to_string());
    }
    Ok(())
}

fn point_bytes_per_sample(data_type: &str) -> Result<usize, String> {
    match data_type {
        "I" => Ok(2),
        "L" | "F" => Ok(4),
        "D" => Ok(8),
        _ => Err(format!("unsupported X3P point DataType '{data_type}'")),
    }
}

fn decode_point(data: &[u8], data_type: &str) -> Result<f64, String> {
    match data_type {
        "I" => {
            let bytes: [u8; 2] = data
                .try_into()
                .map_err(|_| "int16 X3P point has the wrong byte width".to_string())?;
            Ok(i16::from_le_bytes(bytes) as f64)
        }
        "L" => {
            let bytes: [u8; 4] = data
                .try_into()
                .map_err(|_| "int32 X3P point has the wrong byte width".to_string())?;
            Ok(i32::from_le_bytes(bytes) as f64)
        }
        "F" => {
            let bytes: [u8; 4] = data
                .try_into()
                .map_err(|_| "float32 X3P point has the wrong byte width".to_string())?;
            Ok(f32::from_le_bytes(bytes) as f64)
        }
        "D" => {
            let bytes: [u8; 8] = data
                .try_into()
                .map_err(|_| "float64 X3P point has the wrong byte width".to_string())?;
            Ok(f64::from_le_bytes(bytes))
        }
        _ => Err(format!("unsupported X3P point DataType '{data_type}'")),
    }
}

fn create_new_file(path: &Path, label: &str) -> Result<File, String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            format!(
                "cannot create {label} {} without overwriting: {e}",
                path.display()
            )
        })
}

fn write_grid_and_verify_data(
    archive: &mut ZipArchive<File>,
    header: &X3pHeader,
    args: &ImportArgs,
    grid_path: &Path,
) -> Result<GridSummary, String> {
    let bytes_per_sample = point_bytes_per_sample(&header.z.data_type)?;
    let expected_point_bytes = (header.width as u64)
        .checked_mul(header.height as u64)
        .and_then(|count| count.checked_mul(bytes_per_sample as u64))
        .ok_or_else(|| "X3P point-data byte count overflowed".to_string())?;
    if expected_point_bytes > MAX_POINT_DATA_BYTES {
        return Err("X3P point data exceeds the 32 MiB importer limit".to_string());
    }

    let spacing_x_mm = header.x.increment * 1_000.0;
    let spacing_y_mm = header.y.increment * 1_000.0;
    let origin_x_mm = header.x.offset * 1_000.0;
    let origin_y_mm = header.y.offset * 1_000.0;
    if ![spacing_x_mm, spacing_y_mm, origin_x_mm, origin_y_mm]
        .iter()
        .all(|value| value.is_finite())
        || spacing_x_mm <= 0.0
        || spacing_y_mm <= 0.0
    {
        return Err(
            "X3P XY spacing/origin could not be represented as finite millimetres".to_string(),
        );
    }

    let reference_plane_m = args.reference_plane_z_um / 1_000_000.0;
    let mut entry = archive
        .by_name(&header.point_data_path)
        .map_err(|e| format!("cannot open PointDataLink entry: {e}"))?;
    if entry.size() != expected_point_bytes {
        return Err(format!(
            "PointDataLink byte count is {}, but dimensions and Z DataType require {expected_point_bytes}",
            entry.size()
        ));
    }

    let output = create_new_file(grid_path, "normalized grid")?;
    let mut writer = BufWriter::new(output);
    let mut grid_hasher = Sha256::new();
    writer
        .write_all(GRID_FORMAT_HEADER)
        .map_err(|e| format!("cannot write normalized grid header: {e}"))?;
    grid_hasher.update(GRID_FORMAT_HEADER);
    let row_bytes = header
        .width
        .checked_mul(bytes_per_sample)
        .ok_or_else(|| "X3P row byte count overflowed".to_string())?;
    let mut row = vec![0u8; row_bytes];
    let mut data_hasher = Md5::new();
    let mut valid_samples = 0usize;
    let mut missing_samples = 0usize;
    let mut sum_height_um = 0.0f64;
    let mut maximum_height_um = f64::NEG_INFINITY;
    let mut normalized_bytes = GRID_FORMAT_HEADER.len() as u64;

    for y in 0..header.height {
        entry
            .read_exact(&mut row)
            .map_err(|e| format!("cannot read X3P point row {y}: {e}"))?;
        data_hasher.update(&row);
        let mut line = String::with_capacity(header.width * 28);
        for x in 0..header.width {
            let start = x * bytes_per_sample;
            let raw = decode_point(&row[start..start + bytes_per_sample], &header.z.data_type)?;
            if x > 0 {
                line.push(',');
            }
            if raw.is_nan() {
                missing_samples += 1;
                line.push_str("NA");
                continue;
            }
            if !raw.is_finite() {
                return Err(format!(
                    "X3P point ({x},{y}) is infinite; only NaN is accepted as a missing floating-point sample"
                ));
            }
            let z_metres = match header.z_encoding {
                ZCoordinateEncoding::DimensionalMetres => raw,
                ZCoordinateEncoding::DimensionlessScaled => {
                    raw * header.z.increment + header.z.offset
                }
            };
            let height_um = (z_metres - reference_plane_m) * 1_000_000.0;
            if !height_um.is_finite() {
                return Err(format!(
                    "X3P point ({x},{y}) overflows while converting to micrometres"
                ));
            }
            valid_samples += 1;
            sum_height_um += height_um;
            if !sum_height_um.is_finite() {
                return Err("sum of normalized X3P heights overflowed".to_string());
            }
            maximum_height_um = maximum_height_um.max(height_um);
            line.push_str(&format!("{height_um:.17e}"));
        }
        line.push('\n');
        let line_bytes = line.as_bytes();
        normalized_bytes = normalized_bytes
            .checked_add(line_bytes.len() as u64)
            .ok_or_else(|| "normalized grid byte count overflowed".to_string())?;
        if normalized_bytes > MAX_NORMALIZED_GRID_BYTES {
            return Err("normalized CSV exceeds the 128 MiB analyzer limit".to_string());
        }
        writer
            .write_all(line_bytes)
            .map_err(|e| format!("cannot write normalized X3P grid row {y}: {e}"))?;
        grid_hasher.update(line_bytes);
    }

    let mut trailing = [0u8; 1];
    let trailing_count = entry
        .read(&mut trailing)
        .map_err(|e| format!("cannot finish reading X3P point data: {e}"))?;
    if trailing_count != 0 {
        return Err("PointDataLink contains bytes beyond the declared matrix".to_string());
    }
    drop(entry);
    writer
        .flush()
        .map_err(|e| format!("cannot flush normalized X3P grid: {e}"))?;

    let computed_data_md5 = format!("{:x}", data_hasher.finalize());
    if computed_data_md5 != header.point_data_md5 {
        return Err(format!(
            "PointDataLink MD5 mismatch: XML declares {}, computed {computed_data_md5}",
            header.point_data_md5
        ));
    }
    if valid_samples == 0 {
        return Err("X3P surface has no finite Z samples".to_string());
    }
    let mean_height_um = sum_height_um / valid_samples as f64;
    if !mean_height_um.is_finite() {
        return Err("mean normalized X3P height is not finite".to_string());
    }

    Ok(GridSummary {
        width: header.width,
        height: header.height,
        spacing_x_mm,
        spacing_y_mm,
        origin_x_mm,
        origin_y_mm,
        mean_height_um,
        max_height_um: maximum_height_um,
        valid_samples,
        missing_samples,
        grid_sha256: format!("{:x}", grid_hasher.finalize()),
    })
}

fn build_sidecar(
    args: &ImportArgs,
    input_relative: &str,
    grid_relative: &str,
    source_sha256: &str,
    header: &X3pHeader,
    summary: &GridSummary,
) -> Value {
    json!({
        "profile_window_id": args.profile_window_id,
        "delay_after_pen_up_ms": args.delay_after_pen_up_ms,
        "mean_height_um": summary.mean_height_um,
        "max_height_um": summary.max_height_um,
        "scan_path": relative_forward_slashes(input_relative),
        "source_sha256": source_sha256,
        "source_metadata": {
            "source_format": "x3p-iso-25178-72",
            "revision": header.revision,
            "feature_type": header.feature_type,
            "origin_label": header.origin_label,
            "x_axis_type": header.x.axis_type,
            "x_data_type": header.x.data_type,
            "x_increment_m": header.x.increment,
            "x_offset_m": header.x.offset,
            "y_axis_type": header.y.axis_type,
            "y_data_type": header.y.data_type,
            "y_increment_m": header.y.increment,
            "y_offset_m": header.y.offset,
            "z_axis_type": header.z.axis_type,
            "z_data_type": header.z.data_type,
            "z_coordinate_encoding": header.z_encoding.as_str(),
            "z_increment_field_m": header.z.increment,
            "z_scale_factor_m": if header.z_encoding == ZCoordinateEncoding::DimensionlessScaled {
                Some(header.z.increment)
            } else {
                None
            },
            "z_offset_m": header.z.offset,
            "reference_plane_z_um": args.reference_plane_z_um,
            "valid_sample_count": summary.valid_samples,
            "missing_sample_count": summary.missing_samples,
            "main_xml_md5": header.main_xml_md5,
            "point_data_md5": header.point_data_md5,
            "auxiliary_entries": header.auxiliary_entries
        },
        "areal_scan": {
            "grid_path": relative_forward_slashes(grid_relative),
            "grid_format": GRID_FORMAT_ID,
            "coordinate_frame_id": args.coordinate_frame_id,
            "reference_plane_id": args.reference_plane_id,
            "width_samples": summary.width,
            "height_samples": summary.height,
            "origin_x_mm": summary.origin_x_mm,
            "origin_y_mm": summary.origin_y_mm,
            "spacing_x_mm": summary.spacing_x_mm,
            "spacing_y_mm": summary.spacing_y_mm,
            "height_unit": "um",
            "sample_order": "row-major-y-increasing-x-fastest",
            "registration_method": "fixture_locked",
            "registration_uncertainty_xy_um": args.registration_uncertainty_xy_um,
            "grid_sha256": summary.grid_sha256
        }
    })
}

fn run(args: ImportArgs) -> Result<(), String> {
    let session_dir = args
        .session_dir
        .canonicalize()
        .map_err(|e| format!("cannot resolve session directory: {e}"))?;
    if !session_dir.is_dir() {
        return Err("--session-dir must identify an existing directory".to_string());
    }
    let input_path = resolve_existing_session_file(&session_dir, &args.input)?;
    let grid_path = prepare_new_session_output(&session_dir, &args.grid, "grid output path")?;
    let metadata_path =
        prepare_new_session_output(&session_dir, &args.metadata, "metadata output path")?;
    if grid_path == metadata_path {
        return Err("grid and metadata outputs must be different files".to_string());
    }
    if input_path == grid_path || input_path == metadata_path {
        return Err("X3P input cannot be overwritten by either output".to_string());
    }
    let archive_size = fs::metadata(&input_path)
        .map_err(|e| format!("cannot inspect X3P input: {e}"))?
        .len();
    if archive_size == 0 || archive_size > MAX_ARCHIVE_BYTES {
        return Err("X3P archive must be non-empty and no larger than 512 MiB".to_string());
    }

    let source_sha256 = sha256_file(&input_path)?;
    let file = File::open(&input_path).map_err(|e| format!("cannot open X3P input: {e}"))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("input is not a readable X3P ZIP archive: {e}"))?;
    let archive_names = validate_archive(&mut archive)?;
    let main_xml = read_small_entry(&mut archive, "main.xml", MAX_XML_BYTES)?;
    let checksum_file = read_small_entry(&mut archive, "md5checksum.hex", MAX_CHECKSUM_BYTES)?;
    let header = parse_header(&main_xml, &checksum_file, &archive_names)?;

    let summary = match write_grid_and_verify_data(&mut archive, &header, &args, &grid_path) {
        Ok(summary) => summary,
        Err(error) => {
            let _ = fs::remove_file(&grid_path);
            return Err(error);
        }
    };

    let source_sha256_after = match sha256_file(&input_path) {
        Ok(digest) => digest,
        Err(error) => {
            let _ = fs::remove_file(&grid_path);
            return Err(error);
        }
    };
    if source_sha256_after != source_sha256 {
        let _ = fs::remove_file(&grid_path);
        return Err(
            "native X3P changed during import; normalized output was discarded".to_string(),
        );
    }

    let sidecar = build_sidecar(
        &args,
        &args.input,
        &args.grid,
        &source_sha256,
        &header,
        &summary,
    );
    let sidecar_bytes = match serde_json::to_vec_pretty(&sidecar) {
        Ok(bytes) => bytes,
        Err(error) => {
            let _ = fs::remove_file(&grid_path);
            return Err(format!("cannot serialize scan sidecar: {error}"));
        }
    };
    let mut sidecar_file = match create_new_file(&metadata_path, "metadata sidecar") {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_file(&grid_path);
            return Err(error);
        }
    };
    if let Err(error) = sidecar_file.write_all(&sidecar_bytes) {
        drop(sidecar_file);
        let _ = fs::remove_file(&grid_path);
        let _ = fs::remove_file(&metadata_path);
        return Err(format!("cannot write metadata sidecar: {error}"));
    }
    if let Err(error) = sidecar_file.flush() {
        drop(sidecar_file);
        let _ = fs::remove_file(&grid_path);
        let _ = fs::remove_file(&metadata_path);
        return Err(format!("cannot flush metadata sidecar: {error}"));
    }
    drop(sidecar_file);

    println!("=== ALADYN X3P IMPORT ===");
    println!("Source: {}", args.input);
    println!("Grid: {}", args.grid);
    println!("Sidecar: {}", args.metadata);
    println!(
        "FeatureType: {}; Revision: {}",
        header.feature_type, header.revision
    );
    println!(
        "Grid: {}x{}; valid {} / missing {}",
        summary.width, summary.height, summary.valid_samples, summary.missing_samples
    );
    println!(
        "XY: origin ({:.9}, {:.9}) mm; pitch ({:.9}, {:.9}) mm",
        summary.origin_x_mm, summary.origin_y_mm, summary.spacing_x_mm, summary.spacing_y_mm
    );
    println!(
        "Height relative to {} ({:.9} um): mean {:.9} um; max sampled {:.9} um",
        args.reference_plane_id,
        args.reference_plane_z_um,
        summary.mean_height_um,
        summary.max_height_um
    );
    println!("Native SHA-256: {source_sha256}");
    println!("Grid SHA-256: {}", summary.grid_sha256);
    println!(
        "Auxiliary archive entries are preserved in the native X3P and ignored as validity masks."
    );
    println!(
        "No rotation, mirroring, resampling, leveling, filtering or hole filling was performed."
    );
    Ok(())
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}");
            print_usage();
            std::process::exit(2);
        }
    };
    if let Err(error) = run(args) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        decode_point, md5_hex, normalize_checksum_manifest, parse_xml_fields, run,
        safe_relative_path, validate_zip_member_reference, ImportArgs, MAX_GRID_EDGE,
        MAX_GRID_SAMPLES,
    };
    use serde_json::{json, Value};
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn temp_dir(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("aladyn-x3p-{label}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn xml_for(
        data_type: &str,
        feature_type: &str,
        size_x: usize,
        size_y: usize,
        size_z: usize,
        point_md5: &str,
        extra_axes: &str,
        extra_data_link: &str,
        point_path: &str,
        z_offset: &str,
    ) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ISO5436_2 xmlns:p="http://www.opengps.eu/2008/ISO5436_2">
  <Record1>
    <Revision>ISO25178-72:2017/DAM1</Revision>
    <FeatureType>{feature_type}</FeatureType>
    <Axes>
      <CX><AxisType>I</AxisType><DataType>D</DataType><Increment>0.0005</Increment><Offset>0.001</Offset></CX>
      <CY><AxisType>I</AxisType><DataType>F</DataType><Increment>0.00075</Increment><Offset>0.002</Offset></CY>
      <CZ><AxisType>A</AxisType><DataType>{data_type}</DataType><Increment>0.000001</Increment>{z_offset}</CZ>
      {extra_axes}
    </Axes>
  </Record1>
  <Record3>
    <MatrixDimension><SizeX>{size_x}</SizeX><SizeY>{size_y}</SizeY><SizeZ>{size_z}</SizeZ></MatrixDimension>
    <DataLink>
      <PointDataLink>{point_path}</PointDataLink>
      <MD5ChecksumPointData>{point_md5}</MD5ChecksumPointData>
      {extra_data_link}
    </DataLink>
  </Record3>
</ISO5436_2>"#
        )
    }

    fn write_x3p(
        path: &PathBuf,
        xml: &str,
        point_data: &[u8],
        manifest_override: Option<&str>,
        extra_entry: Option<(&str, &[u8])>,
    ) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        writer.start_file("main.xml", options).unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        writer.start_file("md5checksum.hex", options).unwrap();
        let manifest = manifest_override
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{}\n", md5_hex(xml.as_bytes())));
        writer.write_all(manifest.as_bytes()).unwrap();
        writer.start_file("bindata/data.bin", options).unwrap();
        writer.write_all(point_data).unwrap();
        if let Some((name, bytes)) = extra_entry {
            writer.start_file(name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn args_for(base: &PathBuf) -> ImportArgs {
        ImportArgs {
            session_dir: base.clone(),
            input: "scan.x3p".to_string(),
            grid: "normalized/scan.csv".to_string(),
            metadata: "normalized/scan.json".to_string(),
            profile_window_id: "fixed-roi-a".to_string(),
            delay_after_pen_up_ms: 250.0,
            coordinate_frame_id: "instrument-fixture-a".to_string(),
            reference_plane_id: "glass-reference-a".to_string(),
            reference_plane_z_um: 4.0,
            registration_uncertainty_xy_um: 0.25,
        }
    }

    fn write_standard_fixture(
        base: &PathBuf,
        data_type: &str,
        feature_type: &str,
        width: usize,
        height: usize,
        size_z: usize,
        point_data: &[u8],
        extra_axes: &str,
        extra_data_link: &str,
        z_offset: &str,
        point_path: &str,
    ) {
        fs::create_dir_all(base.join("normalized")).unwrap();
        let point_md5 = md5_hex(point_data);
        let xml = xml_for(
            data_type,
            feature_type,
            width,
            height,
            size_z,
            &point_md5,
            extra_axes,
            extra_data_link,
            point_path,
            z_offset,
        );
        write_x3p(&base.join("scan.x3p"), &xml, point_data, None, None);
    }

    #[test]
    fn point_decoders_support_all_standard_numeric_widths() {
        assert_eq!(decode_point(&(-12i16).to_le_bytes(), "I").unwrap(), -12.0);
        assert_eq!(
            decode_point(&(123456i32).to_le_bytes(), "L").unwrap(),
            123456.0
        );
        assert_eq!(decode_point(&(1.25f32).to_le_bytes(), "F").unwrap(), 1.25);
        assert_eq!(decode_point(&(-2.5f64).to_le_bytes(), "D").unwrap(), -2.5);
    }

    #[test]
    fn xml_parser_resolves_predefined_and_numeric_character_references() {
        let xml = br#"<ISO5436_2><Record1><Comment>A&amp;B &#x3BC; &#181;</Comment></Record1></ISO5436_2>"#;
        let (fields, _, _) = parse_xml_fields(xml).unwrap();
        assert_eq!(fields["Record1/Comment"], "A&B μ µ");

        let custom = br#"<ISO5436_2><Record1><Comment>&custom;</Comment></Record1></ISO5436_2>"#;
        assert!(parse_xml_fields(custom)
            .unwrap_err()
            .contains("custom XML entity"));
        let invalid_codepoint =
            br#"<ISO5436_2><Record1><Comment>&#0;</Comment></Record1></ISO5436_2>"#;
        assert!(parse_xml_fields(invalid_codepoint).is_err());
    }

    #[test]
    fn checksum_manifest_accepts_plain_and_md5sum_forms() {
        let digest = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            normalize_checksum_manifest(format!("{digest}\n").as_bytes()).unwrap(),
            digest
        );
        assert_eq!(
            normalize_checksum_manifest(format!("{digest} *main.xml\n").as_bytes()).unwrap(),
            digest
        );
        assert!(normalize_checksum_manifest(format!("{digest} other.xml").as_bytes()).is_err());
        assert!(normalize_checksum_manifest(b"not-a-checksum").is_err());
    }

    #[test]
    fn zip_member_references_reject_traversal_and_windows_separators() {
        assert!(validate_zip_member_reference("bindata/data.bin").is_ok());
        assert!(validate_zip_member_reference("../data.bin").is_err());
        assert!(validate_zip_member_reference("bindata/../../outside").is_err());
        assert!(validate_zip_member_reference("bindata\\data.bin").is_err());
        assert!(validate_zip_member_reference("/absolute/data.bin").is_err());
    }

    #[test]
    fn session_relative_paths_reject_parent_components() {
        assert!(safe_relative_path("native/scan.x3p", "input").is_ok());
        assert!(safe_relative_path("../scan.x3p", "input").is_err());
        assert!(safe_relative_path("C:\\scan.x3p", "input").is_err());
        assert!(safe_relative_path("", "input").is_err());
    }

    #[test]
    fn normalized_grid_limits_match_the_analyzer_contract() {
        assert_eq!(MAX_GRID_EDGE, 2048);
        assert_eq!(MAX_GRID_SAMPLES, 4_194_304);
    }

    #[test]
    fn md5_matches_the_standard_empty_string_vector() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
    }

    #[test]
    fn importer_applies_z_scale_offset_reference_plane_and_preserves_nan_as_na() {
        let base = temp_dir("signed-conversion");
        let values = [1.0f32, 2.0, 3.0, f32::NAN];
        let data = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        write_standard_fixture(
            &base,
            "F",
            "SUR",
            2,
            2,
            1,
            &data,
            "",
            "",
            "<Offset>0.000002</Offset>",
            "bindata/data.bin",
        );

        run(args_for(&base)).unwrap();

        let csv = fs::read_to_string(base.join("normalized/scan.csv")).unwrap();
        let rows = csv.lines().skip(1).collect::<Vec<_>>();
        assert_eq!(rows.len(), 2);
        let first = rows[0].split(',').collect::<Vec<_>>();
        let second = rows[1].split(',').collect::<Vec<_>>();
        assert!((first[0].parse::<f64>().unwrap() + 1.0).abs() < 1.0e-12);
        assert!(first[1].parse::<f64>().unwrap().abs() < 1.0e-12);
        assert!((second[0].parse::<f64>().unwrap() - 1.0).abs() < 1.0e-12);
        assert_eq!(second[1], "NA");
        let sidecar: Value =
            serde_json::from_slice(&fs::read(base.join("normalized/scan.json")).unwrap()).unwrap();
        assert_eq!(sidecar["mean_height_um"], json!(0.0));
        assert!((sidecar["max_height_um"].as_f64().unwrap() - 1.0).abs() < 1.0e-12);
        assert_eq!(sidecar["source_metadata"]["valid_sample_count"], json!(3));
        assert_eq!(sidecar["source_metadata"]["missing_sample_count"], json!(1));
        assert_eq!(
            sidecar["source_metadata"]["reference_plane_z_um"],
            json!(4.0)
        );
        assert_eq!(sidecar["areal_scan"]["origin_x_mm"], json!(1.0));
        assert_eq!(sidecar["areal_scan"]["origin_y_mm"], json!(2.0));
        assert_eq!(sidecar["areal_scan"]["spacing_x_mm"], json!(0.5));
        assert_eq!(sidecar["areal_scan"]["spacing_y_mm"], json!(0.75));
        assert_eq!(
            sidecar["areal_scan"]["sample_order"],
            json!("row-major-y-increasing-x-fastest")
        );

        let native_before = fs::read(base.join("scan.x3p")).unwrap();
        assert!(!native_before.is_empty());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn iso5436_dimensional_absolute_z_is_not_multiplied_by_increment() {
        let base = temp_dir("legacy-dimensional-z");
        let values = [1.0e-6f32, 2.0e-6, 3.0e-6, f32::NAN];
        let data = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        let mut xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        xml = xml.replace(
            "<Revision>ISO25178-72:2017/DAM1</Revision>",
            "<Revision>ISO5436 - 2000</Revision>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        fs::create_dir_all(base.join("normalized")).unwrap();

        let mut args = args_for(&base);
        args.reference_plane_z_um = 2.0;
        run(args).unwrap();

        let csv = fs::read_to_string(base.join("normalized/scan.csv")).unwrap();
        let rows = csv.lines().skip(1).collect::<Vec<_>>();
        let first = rows[0].split(',').collect::<Vec<_>>();
        assert!((first[0].parse::<f64>().unwrap() + 1.0).abs() < 1.0e-6);
        assert!(first[1].parse::<f64>().unwrap().abs() < 1.0e-6);
        let sidecar: Value =
            serde_json::from_slice(&fs::read(base.join("normalized/scan.json")).unwrap()).unwrap();
        assert_eq!(
            sidecar["source_metadata"]["z_coordinate_encoding"],
            json!("dimensional-metres")
        );
        assert_eq!(sidecar["source_metadata"]["z_scale_factor_m"], Value::Null);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn importer_rejects_unknown_revision_and_unverified_legacy_z_translation() {
        let data = [0.0f32; 4]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();

        let base = temp_dir("unknown-revision");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let mut xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        xml = xml.replace(
            "<Revision>ISO25178-72:2017/DAM1</Revision>",
            "<Revision>UNRECOGNIZED-REVISION</Revision>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("unsupported X3P Revision"), "{error}");
        fs::remove_dir_all(base).unwrap();

        let base = temp_dir("legacy-z-offset");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let mut xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0.000001</Offset>",
        );
        xml = xml.replace(
            "<Revision>ISO25178-72:2017/DAM1</Revision>",
            "<Revision>ISO5436 - 2000</Revision>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("non-zero Z Offset"), "{error}");
        fs::remove_dir_all(base).unwrap();

        let base = temp_dir("missing-dam1-z-offset");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset/>",
        );
        // The synthetic Amd1 fixture must include CZ/Offset; do not default
        // absent dimensionless-coordinate translation to zero.
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("Record1/Axes/CZ/Offset"), "{error}");
        fs::remove_dir_all(base).unwrap();

        let base = temp_dir("missing-xy-offset");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        )
        .replace("<Offset>0.001</Offset>", "");
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("Record1/Axes/CX/Offset"), "{error}");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn empty_legacy_z_offset_is_treated_as_zero_but_xy_offsets_are_required() {
        let base = temp_dir("empty-z-offset");
        let values = [0.0f32; 4];
        let data = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        fs::create_dir_all(base.join("normalized")).unwrap();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset/>",
        )
        .replace(
            "<Revision>ISO25178-72:2017/DAM1</Revision>",
            "<Revision>ISO5436 - 2000</Revision>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        run(args_for(&base)).unwrap();
        let sidecar: Value =
            serde_json::from_slice(&fs::read(base.join("normalized/scan.json")).unwrap()).unwrap();
        assert_eq!(sidecar["source_metadata"]["z_offset_m"], json!(0.0));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn importer_rejects_rotation_and_valid_points_mask_instead_of_ignoring_them() {
        for (label, extra_axes, extra_link, expected) in [
            (
                "rotation",
                "<Rotation><R11>1</R11></Rotation>",
                "",
                "Rotation",
            ),
            (
                "valid-mask",
                "",
                "<ValidPointsLink>bindata/valid.bin</ValidPointsLink>",
                "ValidPointsLink",
            ),
        ] {
            let base = temp_dir(label);
            let data = [0.0f32; 4]
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect::<Vec<_>>();
            write_standard_fixture(
                &base,
                "F",
                "SUR",
                2,
                2,
                1,
                &data,
                extra_axes,
                extra_link,
                "<Offset>0</Offset>",
                "bindata/data.bin",
            );
            let error = run(args_for(&base)).unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert!(!base.join("normalized/scan.csv").exists());
            fs::remove_dir_all(base).unwrap();
        }
    }

    #[test]
    fn importer_rejects_non_surface_and_multilayer_inputs() {
        for (label, feature, size_z, expected) in [
            ("profile", "PRF", 1, "FeatureType"),
            ("point-cloud", "PCL", 1, "FeatureType"),
            ("multilayer", "SUR", 2, "SizeZ=1"),
        ] {
            let base = temp_dir(label);
            let data = [0.0f32; 4]
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect::<Vec<_>>();
            write_standard_fixture(
                &base,
                "F",
                feature,
                2,
                2,
                size_z,
                &data,
                "",
                "",
                "<Offset>0</Offset>",
                "bindata/data.bin",
            );
            let error = run(args_for(&base)).unwrap_err();
            assert!(error.contains(expected), "{error}");
            fs::remove_dir_all(base).unwrap();
        }
    }

    #[test]
    fn importer_rejects_bad_xml_and_point_data_checksums() {
        let base = temp_dir("bad-xml-md5");
        let data = [1.0f32, 2.0, 3.0, 4.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        write_x3p(
            &base.join("scan.x3p"),
            &xml,
            &data,
            Some("ffffffffffffffffffffffffffffffff"),
            None,
        );
        fs::create_dir_all(base.join("normalized")).unwrap();
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("main.xml MD5 mismatch"));
        assert!(!base.join("normalized/scan.csv").exists());
        fs::remove_dir_all(base).unwrap();

        let base = temp_dir("bad-point-md5");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            "ffffffffffffffffffffffffffffffff",
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data, None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("PointDataLink MD5 mismatch"));
        assert!(!base.join("normalized/scan.csv").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn importer_rejects_traversal_entry_and_point_data_size_mismatch() {
        let base = temp_dir("traversal-entry");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let data = [0.0f32; 4]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        write_x3p(
            &base.join("scan.x3p"),
            &xml,
            &data,
            None,
            Some(("../escape.bin", b"escape")),
        );
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("unsafe or escaping path"));
        fs::remove_dir_all(base).unwrap();

        let base = temp_dir("point-size-mismatch");
        fs::create_dir_all(base.join("normalized")).unwrap();
        let xml = xml_for(
            "F",
            "SUR",
            2,
            2,
            1,
            &md5_hex(&data),
            "",
            "",
            "bindata/data.bin",
            "<Offset>0</Offset>",
        );
        write_x3p(&base.join("scan.x3p"), &xml, &data[..12], None, None);
        let error = run(args_for(&base)).unwrap_err();
        assert!(error.contains("require 16"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn importer_rejects_all_missing_and_infinite_height_maps() {
        for (label, values, expected) in [
            ("all-nan", [f32::NAN; 4], "no finite Z samples"),
            ("infinite", [0.0, f32::INFINITY, 1.0, 2.0], "is infinite"),
        ] {
            let base = temp_dir(label);
            fs::create_dir_all(base.join("normalized")).unwrap();
            let data = values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect::<Vec<_>>();
            write_standard_fixture(
                &base,
                "F",
                "SUR",
                2,
                2,
                1,
                &data,
                "",
                "",
                "<Offset>0</Offset>",
                "bindata/data.bin",
            );
            let error = run(args_for(&base)).unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert!(!base.join("normalized/scan.csv").exists());
            fs::remove_dir_all(base).unwrap();
        }
    }
}
