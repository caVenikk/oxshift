//! `oxshift-python`: the Oxshift Python IDE. Composes the platform workbench
//! with what is specific to Python (file type icons, tool windows, the
//! interpreter widget, running files, the language services, the type
//! engine widget, packages and source roots in the project tree, the
//! virtual environment's activation in the terminal).

pub mod database;
mod debug;
pub mod debugger_settings;
pub mod interpreter;
pub mod module_doc;
mod new_items;
pub mod run;
pub mod services;
pub mod settings_pages;
pub mod terminal;
pub mod type_engine;

use std::path::{Path, PathBuf};

use ui::icons::{IconName, IconSvg};
use workbench::{
    AutoExclusions, FileAssociation, FileType, NavigationHooks, Product, RootKind, RunHook,
    StripeItem, TreeHooks,
};

/// Icons of the Python product (IntelliJ Platform Community, Apache-2.0,
/// see NOTICE).
const ICONS: &[IconSvg] = &[
    IconSvg {
        name: "python/packages",
        light: include_bytes!("../assets/icons/pythonPackages@20x20.svg"),
        dark: Some(include_bytes!(
            "../assets/icons/pythonPackages@20x20_dark.svg"
        )),
    },
    IconSvg {
        name: "python/console",
        light: include_bytes!("../assets/icons/pythonConsoleToolWindow@20x20.svg"),
        dark: Some(include_bytes!(
            "../assets/icons/pythonConsoleToolWindow@20x20_dark.svg"
        )),
    },
    IconSvg {
        name: "python/pyProjectModule",
        light: include_bytes!("../assets/icons/pyProjectModule.svg"),
        dark: Some(include_bytes!("../assets/icons/pyProjectModule_dark.svg")),
    },
];

/// Packages, modules and source roots in the project tree (ADR 0013), as
/// the reference IDE's Python plugin shows them: a folder with
/// `__init__.py` is a package (`PyDirectoryIconProvider`), a folder with
/// `pyproject.toml` a module of its own with the Python badge on its
/// folder (the pyproject.toml project model PyCharm turns on); *Mark
/// Directory As* offers Sources Root before Excluded and Test Sources Root
/// after it (`PyCharm.MarkRootGroup`), and only a sources root can be
/// marked inside a source root (`PythonModuleTypeBase`).
fn tree() -> TreeHooks {
    TreeHooks {
        root_kinds: vec![
            RootKind {
                id: project::roots::SOURCES,
                name: "Sources Root",
                icon: IconName::SOURCE_ROOT,
                inner: true,
                after_excluded: false,
            },
            RootKind {
                id: project::roots::TESTS,
                name: "Test Sources Root",
                icon: IconName::TEST_ROOT,
                inner: false,
                after_excluded: true,
            },
        ],
        module_markers: &["pyproject.toml"],
        module_icon: Some(IconName("python/pyProjectModule")),
    }
}

/// The other file types of the reference's Python plugin: requirements
/// files and the `py.typed` marker, both drawn as text.
fn python_files() -> [FileType; 2] {
    [
        FileType {
            file_names_any_case: &["requirements.txt"],
            ..FileType::plain("Requirements", &[], IconName::FILE_TEXT).with_comment("# ")
        },
        FileType {
            file_names_any_case: &["py.typed"],
            ..FileType::plain("PyTyped", &[], IconName::FILE_TEXT)
        },
    ]
}

/// Python files of the platform's types, as the reference's Python, TOML
/// and conda support associate them.
const FILE_ASSOCIATIONS: [FileAssociation; 7] = [
    FileAssociation {
        mask: "pyproject.toml",
        file_type: "TOML",
    },
    FileAssociation {
        mask: "Pipfile",
        file_type: "TOML",
    },
    FileAssociation {
        mask: "pdm.lock",
        file_type: "TOML",
    },
    FileAssociation {
        mask: "poetry.lock",
        file_type: "TOML",
    },
    FileAssociation {
        mask: "uv.lock",
        file_type: "TOML",
    },
    FileAssociation {
        mask: "environment.yml",
        file_type: "YAML",
    },
    FileAssociation {
        mask: "environment.yaml",
        file_type: "YAML",
    },
];

/// Virtual environments are excluded from a project on their own, as the
/// reference IDE does: every folder named `.venv`, and (standing in for the
/// environment of the project's interpreter until interpreters are chosen
/// in the IDE) a folder under the project root that holds a `pyvenv.cfg`.
const EXCLUDED: AutoExclusions = AutoExclusions {
    dir_names: &[".venv"],
    root_dir_markers: &["pyvenv.cfg"],
};

/// Source roots as the reference IDE marks them when a folder opens as a
/// project: the root package folder that `setup.py` names
/// (`package_dir={"": "lib"}`), and the folder `src`.
fn source_roots(root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join("setup.py"))
        && let Some(dir) = root_package_dir(&text)
    {
        let dir = root.join(dir);
        if dir.is_dir() {
            roots.push(dir);
        }
    }
    let src = root.join("src");
    if src.is_dir() && !roots.contains(&src) {
        roots.push(src);
    }
    roots
}

/// The folder of the root package in a `setup(...)` call: the value of the
/// empty key of its `package_dir` dictionary.
fn root_package_dir(setup_py: &str) -> Option<String> {
    let at = setup_py.find("package_dir")?;
    let rest = &setup_py[at + "package_dir".len()..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let body = rest.strip_prefix('{')?;
    let body = &body[..body.find('}')?];
    let strings = |text: &str| -> Vec<String> {
        let mut out = Vec::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '"' || c == '\'' {
                out.push(chars.by_ref().take_while(|&x| x != c).collect());
            }
        }
        out
    };
    body.split(',').find_map(|pair| {
        let (key, value) = pair.split_once(':')?;
        let key = strings(key);
        let value = strings(value);
        (key.len() == 1 && key[0].is_empty() && value.len() == 1).then(|| value[0].clone())
    })
}

/// A Python file's location in Go to File: its package, the folder from
/// its source root with dots (`flask.sansio`).
fn file_location(name: &str, folder: &str) -> Option<String> {
    let python = [".py", ".pyi", ".pyw"].iter().any(|e| name.ends_with(e));
    python.then(|| folder.replace('/', "."))
}

/// Registers the product's commands, globals and icons (called by the
/// workbench at the end of its `init`).
fn init(cx: &mut gpui::App) {
    settings_ui::first_run::enable_pycharm(cx);
    interpreter::init(cx);
    services::init(cx);
    type_engine::init(cx);
}

/// Start the Python IDE using the process arguments.
pub fn launch() {
    // The platform learns the product's names before anything reads a
    // setting.
    brand::install();
    // On Windows the IDE is also its own Ctrl+C sender for the Run tool
    // window (the reference uses a helper program the same way): started
    // with `--<slug>-send-ctrl-c <pid>` it only sends Ctrl+C and exits.
    process::run_interrupt_helper_if_requested();
    process::set_interrupt_helper(process::InterruptHelper::current_exe());
    // The configured Python interpreters live in the configuration folder.
    crate::interpreter::keep_in_config_dir();
    let paths = std::env::args_os().skip(1).map(Into::into).collect();
    workbench::run(crate::product(), paths);
}

/// The Python product for the workbench.
pub fn product() -> Product {
    let product = Product {
        name: brand::PRODUCT_NAME,
        app_info: brand::INFO,
        file_types: python_files().into(),
        file_associations: FILE_ASSOCIATIONS.to_vec(),
        icons: ICONS.to_vec(),
        caption_icon: Some(IconSvg {
            name: "product/python-caption",
            light: brand::CAPTION_ICON,
            dark: None,
        }),
        left_stripe_bottom: vec![
            StripeItem {
                id: "stripe-python-packages",
                icon: IconName("python/packages"),
                title: "Python Packages",
            },
            StripeItem {
                id: "stripe-python-console",
                icon: IconName("python/console"),
                title: "Python Console",
            },
        ],
        // The reference's order: the type engine, then the interpreter.
        status_widgets: vec![type_engine::status_widget(), interpreter::status_widget()],
        editor_headers: Vec::new(),
        // The reference IDE's masks for Python: the language's files, then
        // markup and styles, then notebooks, stubs and Cython.
        find_file_masks: vec![
            "*.py", "*.xml", "*.html", "*.css", "*.ipynb", "*.pyi", "*.pyx", "*.pxd", "*.pxi",
        ],
        auto_excluded: EXCLUDED,
        navigation: NavigationHooks {
            source_roots: Some(source_roots),
            file_location: Some(file_location),
            package_markers: &["__init__.py"],
        },
        init: vec![workbench::Init::new(init)],
        keymaps: Vec::new(),
        run: Some(RunHook::new(run::PythonRunProvider)),
        code_intel: vec![workbench::CodeIntelHook::new(
            services::PythonCodeIntel::new(),
        )],
        debug: Some(debug::debug_hook()),
        new_items: new_items::new_items(),
        tree: tree(),
        // The Python group: Type Engine and Tools > External Tools.
        settings_pages: settings_pages::pages(),
        terminal: Some(terminal::hook()),
        // The Welcome tab carries the Python icon; New Script and New
        // Notebook come before the platform's tiles (`PyWelcomeFeatures`).
        welcome: workbench::welcome::WelcomeHook {
            icon: Some(IconName("python/file")),
            tiles: welcome_tiles(),
        },
        tool_windows: Vec::new(),
    }
    // The database module (ADR 0022): the Database tool window and the
    // data sources of the project.
    .with_module(database::module());
    syntax_pack::with_shared_syntax(product, sql_highlight::file_type)
}

/// The product with its language services finding tools only in the
/// project interpreter's folder and in `search`, for tests: the tools of
/// the machine never start.
pub fn product_with_tools(search: py_lsp::SearchPaths) -> Product {
    Product {
        code_intel: vec![workbench::CodeIntelHook::new(
            services::PythonCodeIntel::with_search(search),
        )],
        ..product()
    }
}

/// New Script (a new `.py` scratch file; the reference makes a
/// `PyCharmMiscProject` with `script.py`) and New Notebook (nothing
/// behind it yet).
fn welcome_tiles() -> Vec<workbench::welcome::WelcomeTile> {
    use workbench::welcome::{TileTint, WelcomeTile};
    vec![
        WelcomeTile {
            label: "New Script",
            icon: IconName("python/file"),
            tint: TileTint::Own,
            command: Some("welcome.new-script"),
            args: Some(r#"{"extension": "py"}"#),
        },
        WelcomeTile::unavailable("New Notebook", IconName::JUPYTER_NOTEBOOK, TileTint::Own),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_syntax_keeps_database_sql_and_standalone_defaults_distinct() {
        let python = product();
        let standalone =
            syntax_pack::with_shared_syntax(Product::default(), sql_highlight::file_type);
        for (product, key_context) in [
            (&python, Some(db_ui::sql::KEY_CONTEXT)),
            (&standalone, None),
        ] {
            let sql: Vec<_> = product
                .file_types
                .iter()
                .filter(|ty| ty.name == "SQL")
                .collect();
            assert_eq!(sql.len(), 1);
            assert_eq!(sql[0].language_id, Some("sql"));
            assert_eq!(sql[0].key_context, key_context);
            assert!(sql[0].highlighter.is_some());
            assert_eq!(sql[0].decorator.is_some(), key_context.is_some());
            assert_eq!(sql[0].context_menu.is_some(), key_context.is_some());
            let py: Vec<_> = product
                .file_types
                .iter()
                .filter(|ty| ty.name == "Python")
                .collect();
            assert_eq!(py.len(), 1);
            assert_eq!(py[0].language_id, Some("python"));
            assert_eq!(py[0].key_context, None);
            assert!(py[0].highlighter.is_some());
        }
        assert_eq!(
            python
                .file_types
                .iter()
                .take(3)
                .map(|ty| ty.name)
                .collect::<Vec<_>>(),
            ["Python", "Requirements", "PyTyped"]
        );
        assert_eq!(python.file_associations.len(), FILE_ASSOCIATIONS.len());
        for (actual, expected) in python
            .file_associations
            .iter()
            .zip(FILE_ASSOCIATIONS.iter())
        {
            assert_eq!(actual.mask, expected.mask);
            assert_eq!(actual.file_type, expected.file_type);
        }
        let names: Vec<_> = python.file_types.iter().map(|ty| ty.name).collect();
        let icon_names: Vec<_> = python.icons.iter().map(|icon| icon.name).collect();
        let reapplied = syntax_pack::with_shared_syntax(python, || panic!("existing SQL must win"));
        assert_eq!(
            reapplied
                .file_types
                .iter()
                .map(|ty| ty.name)
                .collect::<Vec<_>>(),
            names
        );
        assert_eq!(
            reapplied
                .icons
                .iter()
                .map(|icon| icon.name)
                .collect::<Vec<_>>(),
            icon_names
        );
    }

    #[test]
    fn source_roots_as_the_reference_marks_them() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(source_roots(root).is_empty());
        std::fs::create_dir(root.join("src")).unwrap();
        assert_eq!(source_roots(root), [root.join("src")]);
        std::fs::create_dir(root.join("lib")).unwrap();
        std::fs::write(
            root.join("setup.py"),
            "setup(\n    name='x',\n    package_dir={'': \"lib\"},\n)\n",
        )
        .unwrap();
        assert_eq!(source_roots(root), [root.join("lib"), root.join("src")]);
        assert_eq!(root_package_dir("setup(package_dir = {'x': 'y'})"), None);
        assert_eq!(
            file_location("app.py", "flask/sansio").as_deref(),
            Some("flask.sansio")
        );
        assert_eq!(file_location("app.rst", "docs"), None);
    }

    /// The Python files of a project root get the reference's types:
    /// lock files and `pyproject.toml` are TOML, requirements files in any
    /// case are requirements, `#!` scripts naming Python are Python.
    #[test]
    fn python_file_types() {
        let p = product();
        let types = workbench::file_types::FileTypes::with_associations(
            &p.file_types,
            &p.file_associations,
        );
        let type_of = |name: &str| types.for_path(Path::new(name)).map(|t| t.name);
        for (name, expected) in [
            ("app.py", "Python"),
            ("stubs.pyi", "Python"),
            ("conftest.py", "Python"),
            ("pyproject.toml", "TOML"),
            ("uv.lock", "TOML"),
            ("poetry.lock", "TOML"),
            ("Pipfile", "TOML"),
            ("environment.yml", "YAML"),
            ("Requirements.TXT", "Requirements"),
            ("py.typed", "PyTyped"),
            ("notes.txt", "Text"),
        ] {
            assert_eq!(type_of(name), Some(expected), "{name}");
        }
        assert_eq!(
            types.icon(Path::new("requirements.txt")),
            IconName::FILE_TEXT
        );
        assert_eq!(
            types.content_type(b"#!/usr/bin/env python3\n"),
            workbench::file_types::Detected::Type("Python")
        );
    }

    #[test]
    fn product_icons_rasterize() {
        let caption = product().caption_icon.unwrap();
        assert_eq!(caption.name, "product/python-caption");
        assert_ne!(caption.name, product().welcome.icon.unwrap().0);
        for size in [20, 30] {
            let image = ui::icons::rasterize(caption.light, size).unwrap();
            let bytes = image.as_bytes(0).unwrap();
            let size = size as usize;
            for corner in [0, size - 1, size * (size - 1), size * size - 1] {
                assert_eq!(
                    bytes[corner * 4 + 3],
                    0,
                    "caption corner must be transparent"
                );
            }
            assert_eq!(bytes[(size * (size / 2) + size / 2) * 4 + 3], 255);
        }
        for icon in ICONS {
            assert!(
                ui::icons::rasterize(icon.light, 32).is_some(),
                "{}",
                icon.name
            );
            assert!(
                ui::icons::rasterize(icon.dark.unwrap(), 32).is_some(),
                "{}",
                icon.name
            );
        }
        assert_eq!(product().left_stripe_bottom.len(), 2);
    }

    /// The reference's kinds of roots for a Python project, in the order
    /// of Mark Directory As: Sources Root before Excluded (and nested in
    /// a source root), Test Sources Root after it (not nested).
    #[test]
    fn python_roots_and_folder_markers() {
        let tree = product().tree;
        let kinds: Vec<_> = tree
            .root_kinds
            .iter()
            .map(|k| (k.id, k.name, k.inner, k.after_excluded))
            .collect();
        assert_eq!(
            kinds,
            [
                (project::roots::SOURCES, "Sources Root", true, false),
                (project::roots::TESTS, "Test Sources Root", false, true),
            ]
        );
        assert_eq!(tree.module_markers, ["pyproject.toml"]);
        assert_eq!(product().navigation.package_markers, ["__init__.py"]);
        let module = tree.module_icon.unwrap();
        assert!(ICONS.iter().any(|i| i.name == module.0));
    }

    #[gpui::test]
    fn python_product_opts_into_pycharm_import(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            workbench::init(cx, &product_with_tools(Default::default()));
            assert!(settings_ui::first_run::supports_pycharm(cx));
            assert!(ui::icons::exists(cx, IconName("import/pycharm")));
        });
    }

    /// Python files are highlighted off the UI thread, and highlighting
    /// follows edits; driven through command ids only.
    #[gpui::test]
    fn python_files_are_highlighted_and_follow_edits(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        use serde_json::{Value, json};

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app.py"), "def main():\n    return 1\n").unwrap();
        let product = std::rc::Rc::new(product_with_tools(Default::default()));
        let window = cx.update(|cx| {
            workbench::init(cx, &product);
            workbench::open_main_window(cx, product.clone())
        });
        let invoke = |cx: &mut gpui::TestAppContext, id: &str, args: Value| -> Value {
            let out = cx
                .update_window(window.into(), |_, window, cx| {
                    ui::command::invoke(id, args, window, cx)
                })
                .unwrap()
                .unwrap_or_else(|e| panic!("{id}: {e:?}"));
            cx.run_until_parked();
            out
        };
        invoke(
            cx,
            "project.open-folder",
            json!({"path": dir.path().display().to_string()}),
        );
        invoke(cx, "project.open-file", json!({"path": "app.py"}));
        let line0 = invoke(cx, "editor.highlights", json!({"line": 0}));
        assert_eq!(line0["current"], json!(true));
        assert_eq!(
            line0["spans"],
            json!([
                {"start": 0, "end": 3, "role": "keyword"},
                {"start": 4, "end": 8, "role": "function-decl"},
            ])
        );
        // Typing a decorator above re-parses incrementally.
        invoke(cx, "editor.type", json!({"text": "@staticmethod\n"}));
        let line0 = invoke(cx, "editor.highlights", json!({"line": 0}));
        assert_eq!(line0["current"], json!(true));
        assert_eq!(line0["spans"][0]["role"], json!("decorator"));
        let line1 = invoke(cx, "editor.highlights", json!({"line": 1}));
        assert_eq!(
            line1["spans"][0],
            json!({"start": 0, "end": 3, "role": "keyword"})
        );
    }

    /// Typing an incomplete line above valid code keeps the code below
    /// highlighted (the lexical layer, ADR 0007).
    #[gpui::test]
    fn highlighting_survives_a_syntax_error_while_typing(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        use serde_json::{Value, json};

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("app.py"),
            "def func_0(a, b=None):\n    return a\n",
        )
        .unwrap();
        let product = std::rc::Rc::new(product_with_tools(Default::default()));
        let window = cx.update(|cx| {
            workbench::init(cx, &product);
            workbench::open_main_window(cx, product.clone())
        });
        let invoke = |cx: &mut gpui::TestAppContext, id: &str, args: Value| -> Value {
            let out = cx
                .update_window(window.into(), |_, window, cx| {
                    ui::command::invoke(id, args, window, cx)
                })
                .unwrap()
                .unwrap_or_else(|e| panic!("{id}: {e:?}"));
            cx.run_until_parked();
            out
        };
        invoke(
            cx,
            "project.open-folder",
            json!({"path": dir.path().display().to_string()}),
        );
        invoke(cx, "project.open-file", json!({"path": "app.py"}));
        let expected = json!([
            {"start": 0, "end": 3, "role": "keyword"},
            {"start": 4, "end": 10, "role": "function-decl"},
        ]);
        let line0 = invoke(cx, "editor.highlights", json!({"line": 0}));
        assert_eq!(
            line0["spans"].as_array().unwrap()[..2],
            expected.as_array().unwrap()[..]
        );
        for text in ["def fib\n", "def fib(\n"] {
            invoke(
                cx,
                "editor.set-selection",
                json!({"anchor": {"line": 0, "column": 0}, "head": {"line": 0, "column": 0}}),
            );
            invoke(cx, "editor.type", json!({"text": text}));
            let after = invoke(cx, "editor.highlights", json!({"line": 1}));
            assert_eq!(after["current"], json!(true));
            assert_eq!(
                after["spans"].as_array().unwrap()[..2],
                expected.as_array().unwrap()[..],
                "after typing {text:?}"
            );
            invoke(cx, "editor.undo", json!(null));
        }
    }

    /// Python editing through real keystrokes of the platform keymap:
    /// Extend Selection follows the syntax tree, Shrink Selection goes back,
    /// quotes pair, and the line comment is `# `.
    #[gpui::test]
    fn python_editing_through_keystrokes(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        use serde_json::{Value, json};

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app.py"), "x = foo(bar, \"baz qux\")\n").unwrap();
        let product = std::rc::Rc::new(product_with_tools(Default::default()));
        let window = cx.update(|cx| {
            workbench::init(cx, &product);
            workbench::open_main_window(cx, product.clone())
        });
        let draw = |cx: &mut gpui::TestAppContext| {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear())
                .unwrap();
        };
        let invoke = |cx: &mut gpui::TestAppContext, id: &str, args: Value| {
            cx.update_window(window.into(), |_, window, cx| {
                ui::command::invoke(id, args, window, cx)
            })
            .unwrap()
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
            draw(cx);
        };
        invoke(
            cx,
            "project.open-folder",
            json!({"path": dir.path().display().to_string()}),
        );
        invoke(cx, "project.open-file", json!({"path": "app.py"}));
        let editor = window
            .read_with(cx, |w, _| w.active_editor().cloned())
            .unwrap()
            .unwrap();
        let selected = |cx: &mut gpui::TestAppContext| {
            editor.read_with(cx, |e, _| {
                e.buffer().slice(e.selections().primary().range())
            })
        };
        let (extend, shrink, comment) = if cfg!(target_os = "macos") {
            ("alt-up", "alt-down", "cmd-/")
        } else {
            ("ctrl-w", "ctrl-shift-w", "ctrl-/")
        };
        invoke(
            cx,
            "editor.set-selection",
            json!({"anchor": {"line": 0, "column": 20}, "head": {"line": 0, "column": 20}}),
        );
        for step in [
            "qux",
            "baz qux",
            "\"baz qux\"",
            "(bar, \"baz qux\")",
            "foo(bar, \"baz qux\")",
            "x = foo(bar, \"baz qux\")",
        ] {
            cx.simulate_keystrokes(window.into(), extend);
            draw(cx);
            assert_eq!(selected(cx), step);
        }
        cx.simulate_keystrokes(window.into(), shrink);
        draw(cx);
        assert_eq!(selected(cx), "foo(bar, \"baz qux\")");

        // Typing at the end of the line: a quote pairs, a bracket closes.
        cx.simulate_keystrokes(window.into(), "end");
        cx.simulate_input(window.into(), " + str(\"a");
        draw(cx);
        let text = editor.read_with(cx, |e, _| e.text());
        assert_eq!(text, "x = foo(bar, \"baz qux\") + str(\"a\")\n");
        cx.simulate_keystrokes(window.into(), comment);
        draw(cx);
        let text = editor.read_with(cx, |e, _| e.text());
        assert_eq!(text, "# x = foo(bar, \"baz qux\") + str(\"a\")\n");
    }
}
