//! Offline Integration promotion for source-controlled build pipelines.
use crate::dependency::package;
use std::fs::{OpenOptions, read_to_string};
use std::io::Write;

/// Stage one new file, leaving inputs and existing outputs untouched.
///
/// # Errors
/// Invalid arguments or documents, conflicts and filesystem failures.
pub fn stage(args: &[String]) -> Result<(), String> {
    let [action, source, argument, output, rest @ ..] = args else {
        return Err(concat!(
            "preprocess DESIGN.xmip VALUES.toml CANDIDATE.xmip | ",
            "export SOURCE.xmip NAME PACKAGE.toml | ",
            "bindings SOURCE.xmip PACKAGE.toml PROFILE.toml | ",
            "import TARGET.xmip PACKAGE.toml CANDIDATE.xmip [PROFILE.toml [VALUES.toml]]"
        )
        .into());
    };
    let read = |file: &str| read_to_string(file).map_err(|why| format!("{file}: {why}"));
    if !rest.is_empty() && (action != "import" || rest.len() > 2) {
        return Err("Unexpected arguments".into());
    }
    let result = match action.as_str() {
        "preprocess" => package::preprocess(&read(source)?, &read(argument)?)?,
        "bindings" => package::bindings(&read(source)?, &read(argument)?)?,
        "import" if rest.len() == 2 => package::import_with_variables(
            &read(source)?,
            &read(argument)?,
            &read(&rest[0])?,
            &read(&rest[1])?,
        )?,
        "import" if !rest.is_empty() => {
            package::import_with_bindings(&read(source)?, &read(argument)?, &read(&rest[0])?)?
        }
        "export" => package::export(&read(source)?, argument)?,
        "import" => package::import(&read(source)?, &read(argument)?)?,
        _ => return Err(format!("Unknown action '{action}'")),
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|why| format!("{output}: {why}"))?;
    file.write_all(result.as_bytes())
        .map_err(|why| why.to_string())?;
    file.sync_all().map_err(|why| why.to_string())
}
