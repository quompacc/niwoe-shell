use super::*;

const PARTS: &str = r#"<?xml version="1.0"?>
<model unit="millimeter" xmlns:p="x"><resources>
<object id="1" type="model"><mesh><vertices>
<vertex x="0" y="0" z="0"/><vertex x='10' y='0' z='0'></vertex>
<vertex x="0" y="10" z="0"/><vertex x="0" y="0" z="10"/></vertices>
<triangles><triangle v1="0" v2="2" v3="1" pid="1"/><triangle v1="0" v2="1" v3="3"/>
<triangle v1="1" v2="2" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="0" v2="1" v3="99"/>
</triangles></mesh></object>
<object id="2" type="other"><mesh><vertices><vertex x="0" y="0" z="0"/>
<vertex x="900" y="0" z="0"/><vertex x="0" y="900" z="0"/></vertices>
<triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object>
</resources><build/></model>"#;

const PLATE: &str = r#"<m:model unit="centimeter" xmlns:m="y"><m:resources>
<m:object id="7"><m:components><m:component p:path="/3D/Objects/Teil.model" objectid="1"/>
<m:component p:path="/3D/Objects/Teil.model" objectid="2"/>
<m:component p:path="/3D/Objects/Teil.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 20 0 0"/>
<m:component objectid="7"/></m:components></m:object></m:resources>
<m:build><m:item objectid="7" transform="2 0 0 0 2 0 0 0 2 5 5 0"/><m:item objectid="44"/></m:build>
</m:model>"#;

fn package(models: &[(&str, &str)]) -> Result<Shell, Trouble> {
    let mut package = Package::default();
    for (name, xml) in models {
        package.model(name, &mut xml.as_bytes())?;
    }
    package.shell()
}

#[test]
fn bodies_stand_where_the_plate_puts_them() {
    let plate = ("3d/3dmodel.model", PLATE);
    let parts = ("3d/objects/teil.model", PARTS);
    // The body that holds itself comes to an end.
    let solid = package(&[plate, parts]).unwrap().done().unwrap();
    assert_eq!((solid.points.len(), solid.faces.len()), (8, 8));
    // Twice as large, in centimetres: from 5 to 5 + 2 * 30.
    assert_eq!(solid.size, [600.0, 200.0, 200.0]);
}

#[test]
fn without_a_plate_all_bodies_are_shown_but_not_what_is_for_the_slicer() {
    let solid = package(&[("a.model", PARTS)]).unwrap().done().unwrap();
    assert_eq!(solid.size, [10.0, 10.0, 10.0]);
    let only = PARTS.replace(r#"type="model""#, r#"type="support""#);
    let solid = package(&[("a.model", &only)]).unwrap().done().unwrap();
    assert_eq!(solid.size[0], 900.0);
    for broken in ["", "<", "<model><object id='1'><vertex x=", "<<<>>>\"'="] {
        assert!(package(&[("a.model", broken)]).unwrap().is_empty());
    }
}

#[test]
fn names_and_sizes_are_read_from_the_list() {
    let said = "Path = 3D/3dmodel.model\nFolder = -\nSize = 4711\nPacked Size = 12\n\n\
                Path = 3D/Objects/a = b.model\nSize = \n";
    let want = [("3d/3dmodel.model", 4711), ("3d/objects/a = b.model", 0)];
    let got = listed(said);
    assert!(got.iter().map(|(n, s)| (n.as_str(), *s)).eq(want));
}

/// The whole way through 7-Zip and the sandbox, where there are both.
#[test]
fn a_real_package_is_unpacked_in_the_sandbox() {
    let dir = std::env::temp_dir().join(format!("niwoe-preview-3mf-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("3D/Objects")).unwrap();
    std::fs::write(dir.join("3D/3dmodel.model"), PLATE).unwrap();
    std::fs::write(dir.join("3D/Objects/Teil.model"), PARTS).unwrap();
    std::fs::write(dir.join("bild.png"), "kein Modell").unwrap();
    let path = dir.join("Teil mit Leerzeichen.3mf");
    let packed = std::process::Command::new("7z")
        .args(["a", "-tzip", "-bd"])
        .arg(&path)
        .args(["bild.png", "3D"])
        .current_dir(&dir)
        .output();
    let there = packed.is_ok_and(|o| o.status.success());
    let mut probe = boxed(&path, "true", 5, MEMORY).unwrap();
    if there && probe.status().is_ok_and(|s| s.success()) {
        let solid = read(&path).unwrap().done().unwrap();
        assert_eq!(solid.size, [600.0, 200.0, 200.0]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
