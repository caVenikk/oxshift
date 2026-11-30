//! Python run configurations in the Oxshift window: a project of the
//! reference IDE with a Python configuration is opened, the configuration
//! is imported and selected, and Run starts it with the project's
//! interpreter (a stand-in shell script, so no Python is needed).

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AppContext as _, TestAppContext, WindowHandle};
use serde_json::{Value, json};
use workbench::Workbench;

fn invoke(
    cx: &mut TestAppContext,
    window: WindowHandle<Workbench>,
    id: &str,
    args: Value,
) -> Value {
    let out = cx
        .update_window(window.into(), |_, window, cx| {
            ui::command::invoke(id, args, window, cx)
        })
        .unwrap()
        .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    cx.run_until_parked();
    out
}

fn wait(
    cx: &mut TestAppContext,
    window: WindowHandle<Workbench>,
    what: &str,
    f: impl Fn(&Value) -> bool,
) -> Value {
    let mut last = Value::Null;
    for _ in 0..2000 {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
        last = invoke(cx, window, "run.state", json!(null));
        if f(&last) {
            return last;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out waiting for {what}: {last:#}");
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const WORKSPACE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project version="4">
  <component name="RunManager" selected="Python.server">
    <configuration name="server" type="PythonConfigurationType" factoryName="Python">
      <module name="demo" />
      <option name="ENV_FILES" value="$PROJECT_DIR$/.env" />
      <option name="INTERPRETER_OPTIONS" value="" />
      <option name="PARENT_ENVS" value="true" />
      <envs>
        <env name="PYTHONUNBUFFERED" value="1" />
        <env name="EXPLICIT" value="yes" />
      </envs>
      <option name="SDK_HOME" value="" />
      <option name="WORKING_DIRECTORY" value="$PROJECT_DIR$/app" />
      <option name="IS_MODULE_SDK" value="true" />
      <option name="ADD_CONTENT_ROOTS" value="true" />
      <option name="ADD_SOURCE_ROOTS" value="true" />
      <option name="RUN_TOOL" value="" />
      <option name="SCRIPT_NAME" value="$PROJECT_DIR$/app/main.py" />
      <option name="PARAMETERS" value="--port 8000" />
      <option name="SHOW_COMMAND_LINE" value="false" />
      <option name="EMULATE_TERMINAL" value="false" />
      <option name="MODULE_MODE" value="false" />
      <option name="REDIRECT_INPUT" value="false" />
      <option name="INPUT_FILE" value="" />
      <method v="2" />
    </configuration>
  </component>
</project>
"#;

/// Prints its arguments, folder and two variables.
#[cfg(unix)]
const PYTHON: &str = "#!/bin/sh\necho \"ARGS:$*\"\necho \"CWD:$(pwd)\"\necho \"FROM_FILE:${FROM_FILE-unset}\"\necho \"EXPLICIT:${EXPLICIT-unset}\"\n";

#[cfg(unix)]
#[gpui::test]
fn an_imported_python_configuration_runs_with_the_project_interpreter(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let root = native_path::canonicalize(dir.path()).unwrap();
    write(&root, ".idea/workspace.xml", WORKSPACE);
    write(&root, ".env", "FROM_FILE=file\n");
    write(&root, "app/main.py", "print('hi')\n");
    write(
        &root,
        ".venv/pyvenv.cfg",
        "home = /usr/bin\nversion = 3.12.1\n",
    );
    let python = root.join(".venv/bin/python");
    write(&root, ".venv/bin/python", PYTHON);
    std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
    let idea = std::fs::read(root.join(".idea/workspace.xml")).unwrap();

    let product = Rc::new(oxshift_python::product_with_tools(Default::default()));
    let window = cx.update(|cx| {
        workbench::init(cx, &product);
        workbench::open_main_window(cx, product.clone())
    });
    cx.run_until_parked();
    invoke(
        cx,
        window,
        "project.open-folder",
        json!({"path": root.display().to_string()}),
    );
    let s = wait(cx, window, "the configurations", |s| {
        s["configurations"]["loading"] == json!(false)
    });
    let config = &s["configurations"]["configurations"][0];
    assert_eq!(config["name"], json!("server"));
    assert_eq!(config["type"], json!("python"));
    assert_eq!(config["type_name"], json!("Python"));
    let widget = &s["widget"];
    assert_eq!(widget["configuration"], json!("server"));
    assert_eq!(widget["configuration_icon"], json!("python/file"));
    assert_eq!(widget["run_tooltip"], json!("Run 'server'"));

    invoke(cx, window, "run.run", json!(null));
    let s = wait(cx, window, "the run", |s| {
        s["tabs"][0]["status"] == json!("terminated")
    });
    assert_eq!(s["tabs"][0]["title"], json!("server"));
    let text: Vec<String> = s["tabs"][0]["console"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect();
    let main = root.join("app/main.py");
    assert_eq!(
        text[0],
        format!("{} {} --port 8000 ", python.display(), main.display())
    );
    assert!(
        text.contains(&format!("ARGS:{} --port 8000", main.display())),
        "{text:?}"
    );
    assert!(
        text.contains(&format!("CWD:{}", root.join("app").display())),
        "{text:?}"
    );
    assert!(text.contains(&"FROM_FILE:file".to_owned()), "{text:?}");
    assert!(text.contains(&"EXPLICIT:yes".to_owned()), "{text:?}");
    assert_eq!(
        std::fs::read(root.join(".idea/workspace.xml")).unwrap(),
        idea
    );

    choose_module_and_cancel(cx, window);
    invoke(cx, window, "run.run", json!(null));
    let state = wait(cx, window, "the saved module run", |s| {
        s["tabs"][0]["status"] == "terminated"
            && s["tabs"][0]["console"]["lines"]
                .as_array()
                .is_some_and(|lines| {
                    lines
                        .iter()
                        .any(|line| line["text"] == "ARGS:-m app.main --port 8000")
                })
    });
    assert!(
        state["tabs"][0]["console"]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line["text"] == "ARGS:-m app.main --port 8000")
    );

    // An interpreter the configuration names that is not here: the
    // project's runs, and the status bar says which replaced which.
    invoke(
        cx,
        window,
        "run.configurations.edit",
        json!({"name": "server"}),
    );
    invoke(
        cx,
        window,
        "run.configurations.dialog.set",
        json!({"field": "interpreter", "value": "uv (gone)"}),
    );
    invoke(cx, window, "run.configurations.dialog.ok", json!(null));
    invoke(cx, window, "run.run", json!(null));
    wait(cx, window, "the second run", |s| {
        s["tabs"][0]["status"] == json!("terminated")
    });
    let state = invoke(cx, window, "workbench.state", json!(null));
    assert_eq!(
        state["message"],
        json!(format!(
            "Python interpreter 'uv (gone)' of 'server' was not found; running with the project interpreter .venv [3.12.1] ({})",
            python.display()
        ))
    );
}

fn draw_windows(cx: &mut TestAppContext) {
    cx.run_until_parked();
    for window in cx.update(|cx| cx.windows()) {
        let _ = cx.update_window(window, |_, window, cx| window.draw(cx).clear());
    }
}

/// The Python dialog and persisted target are covered on every CI platform;
/// only the separate shell-backed interpreter/argv test above is Unix-only.
#[gpui::test]
fn python_target_mouse_selection_save_reopen_and_cancel(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let root = native_path::canonicalize(dir.path()).unwrap();
    write(&root, ".idea/workspace.xml", WORKSPACE);
    write(&root, "app/main.py", "print('hi')\n");
    let product = Rc::new(oxshift_python::product_with_tools(Default::default()));
    let window = cx.update(|cx| {
        workbench::init(cx, &product);
        workbench::open_main_window(cx, product.clone())
    });
    cx.run_until_parked();
    invoke(
        cx,
        window,
        "project.open-folder",
        json!({"path": root.display().to_string()}),
    );
    wait(cx, window, "the configurations", |s| {
        s["configurations"]["loading"] == json!(false)
    });
    choose_module_and_cancel(cx, window);
    invoke(
        cx,
        window,
        "run.configurations.edit",
        json!({"name": "server"}),
    );
    let state = invoke(cx, window, "run.state", json!(null));
    assert_eq!(
        state["edit_dialog"]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == "target")
            .unwrap()["value"],
        "module"
    );
    assert_eq!(
        state["edit_dialog"]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == "script")
            .unwrap()["value"],
        "app.main"
    );
}

fn choose_module_and_cancel(cx: &mut TestAppContext, window: WindowHandle<Workbench>) {
    // Use real hit-tested controls for the target change, not DialogSet.
    invoke(
        cx,
        window,
        "run.configurations.edit",
        json!({"name": "server"}),
    );
    draw_windows(cx);
    let main_window = window.into();
    let dialog_window = cx
        .update(|cx| ui::dialog_window::modal_of(main_window, cx))
        .unwrap();
    let target = gpui::VisualTestContext::from_window(dialog_window, cx)
        .debug_bounds("run-dialog-choice:target")
        .unwrap();
    gpui::VisualTestContext::from_window(dialog_window, cx)
        .simulate_click(target.center(), gpui::Modifiers::none());
    draw_windows(cx);
    let popup = cx
        .update(|cx| {
            cx.windows()
                .into_iter()
                .find(|w| *w != main_window && *w != dialog_window)
        })
        .unwrap_or(dialog_window);
    let module = gpui::VisualTestContext::from_window(popup, cx)
        .debug_bounds("menu-item:module")
        .unwrap();
    gpui::VisualTestContext::from_window(popup, cx)
        .simulate_click(module.center(), gpui::Modifiers::none());
    draw_windows(cx);
    let state = invoke(cx, window, "run.state", json!(null));
    let fields = state["edit_dialog"]["fields"].as_array().unwrap();
    assert_eq!(
        fields.iter().find(|f| f["id"] == "target").unwrap()["value"],
        "module"
    );
    assert_eq!(
        fields.iter().find(|f| f["id"] == "script").unwrap()["kind"],
        "text"
    );
    assert_eq!(
        fields.iter().find(|f| f["id"] == "script").unwrap()["label"],
        "Module name:"
    );
    invoke(
        cx,
        window,
        "run.configurations.dialog.set",
        json!({"field": "script", "value": "app.main"}),
    );
    invoke(cx, window, "run.configurations.dialog.ok", json!(null));
    invoke(
        cx,
        window,
        "run.configurations.edit",
        json!({"name": "server"}),
    );
    draw_windows(cx);
    let state = invoke(cx, window, "run.state", json!(null));
    assert_eq!(
        state["edit_dialog"]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == "target")
            .unwrap()["value"],
        "module"
    );
    // An unsaved mouse change followed by Cancel keeps the saved module.
    let dialog_window = cx
        .update(|cx| ui::dialog_window::modal_of(main_window, cx))
        .unwrap();
    let target = gpui::VisualTestContext::from_window(dialog_window, cx)
        .debug_bounds("run-dialog-choice:target")
        .unwrap();
    gpui::VisualTestContext::from_window(dialog_window, cx)
        .simulate_click(target.center(), gpui::Modifiers::none());
    draw_windows(cx);
    let popup = cx
        .update(|cx| {
            cx.windows()
                .into_iter()
                .find(|w| *w != main_window && *w != dialog_window)
        })
        .unwrap_or(dialog_window);
    let script = gpui::VisualTestContext::from_window(popup, cx)
        .debug_bounds("menu-item:script")
        .unwrap();
    gpui::VisualTestContext::from_window(popup, cx)
        .simulate_click(script.center(), gpui::Modifiers::none());
    draw_windows(cx);
    invoke(cx, window, "run.configurations.dialog.cancel", json!(null));
}
