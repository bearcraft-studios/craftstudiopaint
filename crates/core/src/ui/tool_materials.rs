//! Sub tools kept as tool materials: the tool group palette's Register tool as material (a
//! material's dialog: its name and where it goes) and Add tool (the tool materials' list, one of
//! them added to the group in hand). The materials' files are kept with the settings, as a sub
//! tool file brought in is; the session does that part (it holds the files).

use std::sync::Arc;

use crate::State;

/// A sub tool registered as a material: its name and the key its file is kept under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolMaterial {
    pub name: String,
    pub key: String,
}

/// Work the session does after the interface's turn, with the files at hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterialJob {
    /// The sub tool in hand written to a file and kept as a material called `name`.
    Register { name: String },
    /// Tool material `index` added to the group in hand, chosen.
    Add { index: usize },
}

/// Register tool as material's dialog: the material's name (the sub tool's at first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterMaterial {
    pub name: String,
    /// Register Image as Material (the material palettes'): the chosen layer's picture goes to this
    /// folder (its path); none: the sub tool in hand (Register tool as material).
    pub picture: Option<String>,
}

/// Add tool's dialog: the tool materials' names as it opened, the one chosen in its list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddTool {
    pub names: Vec<String>,
    pub chosen: Option<usize>,
}

/// Add from default's dialog: the tool in hand's default groups and their sub tools' names, the
/// group shown (its list), the sub tool chosen in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddDefault {
    pub groups: Vec<(String, Vec<String>)>,
    pub group: usize,
    pub chosen: Option<usize>,
}

impl AddDefault {
    /// The shown group's sub tools' names.
    pub fn names(&self) -> &[String] {
        self.groups.get(self.group).map_or(&[], |g| g.1.as_slice())
    }
}

/// GUESS (no facts on its look): Add from default's dialog, units; its group list's number.
pub const DEFAULT_SIZE: (f32, f32) = (420.0, 440.0);
pub const DEFAULT_GROUP_LIST: u8 = 0;
/// Create custom tool's Output process list (ours: the kinds our sub tools come in, by the words
/// Tool Properties shows for them) and the list's number.
pub const CUSTOM_OUTPUTS: [&str; 3] = ["Direct draw", "Brush", "Eraser"];
pub const CUSTOM_OUTPUT_LIST: u8 = 0;
/// A new tool of one's own's first name (our words, GUESS).
pub const CUSTOM_NAME: &str = "Custom tool";

/// GUESS (no facts on the dialogs' looks): Register tool as material's dialog, units.
pub const REGISTER_SIZE: (f32, f32) = (420.0, 230.0);
/// GUESS: Add tool's dialog, units.
pub const ADD_SIZE: (f32, f32) = (420.0, 320.0);
/// GUESS: the tool materials' rows, units.
pub const ROW: f32 = 26.0;
/// The one place our tool materials go (GUESS: the material palette's own tree is not built).
pub const FOLDER: &str = "Tool";
/// The most tool materials kept (ours).
pub const MOST: usize = 200;

/// The interface's tool material work done with the files at hand: a sub tool registered (its
/// file kept with the settings), a tool material added to the group in hand. The user is told
/// what couldn't be done.
pub(crate) fn run_jobs(st: &mut State) {
    let jobs = std::mem::take(&mut st.ui.material_jobs);
    for job in jobs {
        match job {
            MaterialJob::Register { name } => register(st, &name),
            MaterialJob::Add { index } => add(st, index),
        }
    }
}

fn register(st: &mut State, name: &str) {
    let tools = st.editor.tools();
    if tools.op().is_some() {
        st.ui.tell("Only drawing sub tools can be registered as materials.".to_owned());
        return;
    }
    if st.ui.tool_materials.len() >= MOST {
        st.ui.tell("There are too many tool materials.".to_owned());
        return;
    }
    let sub = tools.sub_tool();
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(64).collect();
    // an empty name: the sub tool's own (ours)
    let name = if name.is_empty() { sub.name.clone() } else { name };
    let tool = tools.tool().map_or("", |t| t.name.as_str());
    let group = tools.group().map_or("", |g| g.name.as_str());
    let icon = crate::sut::icon_for(sub.settings.kind, tool, group);
    let original = sub.kept.as_ref().and_then(|k| st.sub_tool_files.get(k)).map(|o| o.as_slice());
    let bytes = crate::sut::write(&name, sub.settings.kind, icon, &sub.settings, original);
    let key = crate::sut::key_of(&bytes);
    if let Some(dir) = &st.settings_dir
        && let Err(e) = crate::settings::keep_sub_tool_file(dir, &key, &bytes)
    {
        log::warn!("keeping tool material {key}: {e}");
    }
    st.sub_tool_files.insert(key.clone(), Arc::new(bytes));
    st.ui.tool_materials.push(ToolMaterial { name, key });
    st.ui.bump_revision();
}

fn add(st: &mut State, index: usize) {
    let Some(m) = st.ui.tool_materials.get(index).cloned() else { return };
    let Some(bytes) = st.sub_tool_files.get(&m.key).cloned() else {
        st.ui.tell("The tool material's file has gone.".to_owned());
        return;
    };
    match crate::sut::read(&m.name, &bytes) {
        Ok(file) => {
            let sub = crate::sut::sub_tool_of(file, m.key);
            if st.editor.tools_mut().add_sub_tool(sub) {
                st.ui.bump_revision();
            } else {
                st.ui.tell("There is no tool to take this sub tool.".to_owned());
            }
        }
        Err(e) => st.ui.tell(e),
    }
}
