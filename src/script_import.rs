//! Scripts that use other scripts: `import "kit";` and
//! `import "kit" as kit;` load `kit.rhai` from the script's own folder.
//!
//! * `import "kit";` makes kit's functions the script's own: call them as
//!   `art(…)` or, when they use `this`, as methods: `sprite.art(…)`.
//! * `import "kit" as kit;` is Rhai's usual form: `kit::art(sprite, …)`.
//!
//! Only files in that one folder can be imported, by plain names (letters,
//! digits, `-`, `_` and spaces), so a script still can't read anything
//! else. Scripts with no folder (the browser, a script typed into a new
//! editor tab with no scripts folder) can't import.

use std::path::{Path, PathBuf};

use rhai::{Engine, EvalAltResult, Module, ModuleResolver, Position, Scope, Shared, AST};

/// How deep imports may go (a imports b imports c…), so a loop of imports
/// stops with an error instead of running forever.
const DEEPEST: usize = 16;

/// The file `name` stands for in `folder`, or why it can't be imported.
pub fn file_for(folder: Option<&Path>, name: &str) -> Result<PathBuf, String> {
    let Some(folder) = folder else {
        return Err(format!(
            "can't import “{name}”: only a script saved in a folder can import others"
        ));
    };
    let stem = name.strip_suffix(".rhai").unwrap_or(name);
    let plain = !stem.is_empty()
        && !stem.starts_with(' ')
        && stem
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '));
    if !plain {
        return Err(format!(
            "can't import “{name}”: give the name of a script in the same folder, like \"kit\""
        ));
    }
    Ok(folder.join(format!("{stem}.rhai")))
}

fn read(folder: Option<&Path>, name: &str) -> Result<(PathBuf, String), String> {
    let file = file_for(folder, name)?;
    let bytes = crate::platform::read(&file)
        .ok_or_else(|| format!("can't import “{name}”: there's no {}", file.display()))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| format!("can't import “{name}”: {} isn't text", file.display()))?;
    Ok((file, text))
}

/// The names in `import "name";` lines (without `as`), in order.
pub fn merged_imports(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("import")?;
            let rest = rest.strip_prefix(char::is_whitespace)?.trim_start();
            let rest = rest.strip_prefix('"')?;
            let (name, after) = rest.split_once('"')?;
            let after = after.trim();
            (after == ";" || after.starts_with(';') && after[1..].trim().starts_with("//"))
                .then(|| name.to_string())
        })
        .collect()
}

/// Compile `source`, with the functions of every `import "name";` (and
/// the ones they import) merged in.
pub fn compile(engine: &Engine, source: &str, folder: Option<&Path>) -> Result<AST, String> {
    let ast = engine.compile(source).map_err(|e| e.to_string())?;
    with_imports(engine, ast, source, folder, 0)
}

fn with_imports(
    engine: &Engine,
    mut ast: AST,
    source: &str,
    folder: Option<&Path>,
    depth: usize,
) -> Result<AST, String> {
    for name in merged_imports(source) {
        if depth >= DEEPEST {
            return Err(format!("imports go more than {DEEPEST} deep (a loop?)"));
        }
        let (file, text) = read(folder, &name)?;
        let mut theirs = engine
            .compile(&text)
            .map_err(|e| format!("in {}: {e}", file.display()))?;
        theirs.set_source(name.as_str());
        let theirs = with_imports(engine, theirs, &text, folder, depth + 1)?;
        // theirs first, so the script's own functions win a clash
        ast = theirs.clone_functions_only().merge(&ast);
    }
    Ok(ast)
}

/// Rhai's side of `import`: loads modules from the one folder.
pub struct Folder(pub Option<PathBuf>);

impl ModuleResolver for Folder {
    fn resolve(
        &self,
        engine: &Engine,
        _source: Option<&str>,
        path: &str,
        pos: Position,
    ) -> Result<Shared<Module>, Box<EvalAltResult>> {
        let fail = |e: String| Box::new(EvalAltResult::ErrorRuntime(e.into(), pos));
        let (file, text) = read(self.0.as_deref(), path).map_err(fail)?;
        let mut ast = engine
            .compile(&text)
            .map_err(|e| fail(format!("in {}: {e}", file.display())))?;
        ast.set_source(path);
        let module = Module::eval_ast_as_new(Scope::new(), &ast, engine)?;
        Ok(module.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_in_the_folder() {
        let dir = Path::new("/scripts");
        assert_eq!(file_for(Some(dir), "kit").unwrap(), dir.join("kit.rhai"));
        assert_eq!(
            file_for(Some(dir), "my kit.rhai").unwrap(),
            dir.join("my kit.rhai")
        );
        for bad in ["../secret", "/etc/kit", "sub/kit", "", "a\\b", "~kit"] {
            assert!(file_for(Some(dir), bad).is_err(), "{bad}");
        }
        assert!(file_for(None, "kit").is_err());
    }

    #[test]
    fn finds_imports_without_as() {
        let s = "import \"kit\";\n  import \"more\"; // helpers\nimport \"m\" as m;\nlet x = 1;";
        assert_eq!(merged_imports(s), ["kit", "more"]);
    }
}
