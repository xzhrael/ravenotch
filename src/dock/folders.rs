use super::*;
use launcher::Item;

pub type Groups = HashMap<String, String>;

fn windows_group(target: &str, root: &str) -> Option<&'static str> {
    let path = target.to_ascii_lowercase();
    let system = path.starts_with(&format!("{}\\", root.to_ascii_lowercase()));
    if system
        || path.contains(r"\start menu\programs\administrative tools\")
        || path.contains(r"\start menu\programs\system tools\")
        || path.contains(r"\start menu\programs\windows powershell\")
    {
        let app = path.rsplit('\\').next()?;
        return Some(
            if matches!(
                app,
                "notepad.exe"
                    | "mspaint.exe"
                    | "win32calc.exe"
                    | "calc.exe"
                    | "snippingtool.exe"
                    | "charmap.exe"
                    | "write.exe"
                    | "wmplayer.exe"
                    | "wordpad.exe"
            ) {
                "Windows Accessories"
            } else {
                "Windows Tools"
            },
        );
    }
    let id = path.strip_prefix("shell:appsfolder\\")?;
    if id.starts_with("microsoft.windows")
        || id.starts_with("microsoftwindows.client.")
        || id.starts_with("windows.")
        || [
            "microsoft.paint",
            "microsoft.screensketch",
            "microsoft.gethelp",
            "microsoft.bing",
            "microsoft.zune",
            "microsoft.xbox",
            "microsoft.microsoftstickynotes",
            "microsoft.people",
            "microsoft.sechealthui",
            "microsoft.todos",
            "microsoft.yourphone",
            "microsoft.gamingapp",
            "microsoft.microsoftsolitairecollection",
        ]
        .iter()
        .any(|prefix| id.starts_with(prefix))
    {
        Some("Windows Apps")
    } else {
        None
    }
}

pub fn defaults(apps: &[Item]) -> Groups {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut groups = Groups::new();
    for app in apps {
        let target = &app.target;
        if matches!(
            app.name.as_str(),
            "Windows Media Player Legacy" | "Windows Media Player" | "WordPad" | "Character Map"
        ) {
            groups.insert(target.clone(), "Windows Accessories".into());
            continue;
        }
        if matches!(
            app.name.as_str(),
            "File Explorer"
                | "Recycle Bin"
                | "Windows Tools"
                | "Windows Backup"
                | "Windows Security"
                | "Control Panel"
                | "Get Started"
                | "Windows Administrative Tools"
        ) {
            groups.insert(target.clone(), "Windows Tools".into());
            continue;
        }
        let resolved = target
            .to_ascii_lowercase()
            .ends_with(".lnk")
            .then(|| shortcut_path(target))
            .flatten();
        if let Some(group) =
            windows_group(target, &root).or_else(|| windows_group(resolved.as_deref()?, &root))
        {
            groups.insert(target.clone(), group.into());
        }
    }
    groups
}

pub enum Tile {
    App(usize),
    Folder(String, Vec<usize>),
}
impl Tile {
    pub fn name<'a>(&'a self, apps: &'a [Item]) -> &'a str {
        match self {
            Self::App(i) => &apps[*i].name,
            Self::Folder(name, _) => name,
        }
    }
}

pub fn group<'a>(target: &str, state: &'a Value, defaults: &'a Groups) -> Option<&'a str> {
    state["drawerGroups"][target]
        .as_str()
        .or_else(|| defaults.get(target).map(String::as_str))
        .filter(|s| !s.is_empty())
}

pub fn tiles(
    apps: &[Item],
    defaults: &Groups,
    state: &Value,
    folder: Option<&str>,
    query: &str,
) -> Vec<Tile> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let mut items = Vec::new();
    let mut folders: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, app) in apps.iter().enumerate() {
        let parent = group(&app.target, state, defaults);
        if folder.is_some() && folder != parent {
            continue;
        }
        if !terms.is_empty() {
            let name = app.name.to_lowercase();
            if !terms.iter().all(|t| name.contains(t)) {
                continue;
            }
        } else if folder.is_none() {
            if let Some(parent) = parent {
                folders.entry(parent).or_default().push(i);
                continue;
            }
        }
        items.push(Tile::App(i));
    }
    if !folders.is_empty() {
        items.extend(
            folders
                .into_iter()
                .map(|(name, ids)| Tile::Folder(name.into(), ids)),
        );
        items.sort_by_cached_key(|tile| tile.name(apps).to_lowercase());
    }
    items
}

pub fn move_to(state: &mut Value, target: &str, name: &str) {
    if !state["drawerGroups"].is_object() {
        state["drawerGroups"] = json!({});
    }
    state["drawerGroups"][target] = json!(name);
}

pub fn create(state: &mut Value, defaults: &Groups, a: &str, b: &str) -> String {
    let mut name = "New folder".to_owned();
    let mut n = 2;
    while defaults.values().any(|v| v == &name)
        || state["drawerGroups"]
            .as_object()
            .is_some_and(|groups| groups.values().any(|v| v == &name))
    {
        name = format!("New folder {n}");
        n += 1;
    }
    move_to(state, a, &name);
    move_to(state, b, &name);
    name
}

pub fn rename(state: &mut Value, defaults: &Groups, old: &str, new: &str) -> bool {
    let new = new.trim();
    if old == new {
        return true;
    }
    if new.is_empty()
        || defaults
            .values()
            .any(|v| v.eq_ignore_ascii_case(new) && v != old)
        || state["drawerGroups"].as_object().is_some_and(|groups| {
            groups.values().any(|v| {
                v.as_str()
                    .is_some_and(|s| s != old && s.eq_ignore_ascii_case(new))
            })
        })
    {
        return false;
    }
    let targets: Vec<_> = defaults
        .keys()
        .filter(|key| group(key, state, defaults) == Some(old))
        .cloned()
        .collect();
    if let Some(groups) = state["drawerGroups"].as_object_mut() {
        for value in groups.values_mut() {
            if value == old {
                *value = json!(new);
            }
        }
    }
    for key in targets {
        move_to(state, &key, new);
    }
    true
}

#[test]
fn virtual_folders_override_defaults_without_touching_pins() {
    let mut state = json!({"dockPins":["A"],"searchPins":[]});
    let defaults = Groups::from([("A".into(), "Windows Tools".into())]);
    assert_eq!(group("A", &state, &defaults), Some("Windows Tools"));
    let name = create(&mut state, &defaults, "A", "B");
    assert!(!rename(&mut state, &defaults, &name, "Windows Tools"));
    assert!(rename(&mut state, &defaults, &name, "Work"));
    move_to(&mut state, "A", "");
    assert_eq!(group("A", &state, &defaults), None);
    assert_eq!(group("B", &state, &defaults), Some("Work"));
    assert_eq!(state["dockPins"], json!(["A"]));
    assert_eq!(state["searchPins"], json!([]));
}

#[test]
fn system_paths_are_matched_on_directory_boundaries() {
    let root = r"C:\Windows";
    assert_eq!(
        windows_group(r"C:\WINDOWS\system32\cmd.exe", root),
        Some("Windows Tools")
    );
    assert_eq!(windows_group(r"C:\WindowsApps\Editor.exe", root), None);
    assert_eq!(
        windows_group(
            r"shell:AppsFolder\Microsoft.WindowsCalculator_xyz!App",
            root
        ),
        Some("Windows Apps")
    );
    assert_eq!(
        windows_group(r"shell:AppsFolder\Vendor.Product_xyz!App", root),
        None
    );
}
