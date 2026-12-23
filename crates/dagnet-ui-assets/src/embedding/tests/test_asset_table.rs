use crate::embedding::_helpers::table::asset_table;
use crate::embedding::tests::test_types::AssetTableTestCase;

#[test]
fn given_a_built_ui_when_its_table_is_written_then_every_file_is_listed_by_served_path_in_order()
-> std::io::Result<()> {
    let test_cases = [
        AssetTableTestCase {
            description: "files in nested directories are served at their relative paths, sorted",
            files: &["theme.js", "index.html", "_app/immutable/start.js"],
            expected_routes: &["/_app/immutable/start.js", "/index.html", "/theme.js"],
        },
        AssetTableTestCase {
            description: "an empty build lists nothing",
            files: &[],
            expected_routes: &[],
        },
    ];
    for test_case in test_cases {
        let dist = tempfile::tempdir()?;
        for file in test_case.files {
            let path = dist.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap_or(dist.path()))?;
            std::fs::write(path, "")?;
        }
        let root = dist.path().canonicalize()?;

        let table = asset_table(dist.path())?;

        let table_of = |routes: &[&str]| -> String {
            let entries: String = routes
                .iter()
                .map(|route| {
                    format!(
                        "    UiAsset {{ path: {route:?}, body: include_bytes!({:?}) }},\n",
                        route
                            .split('/')
                            .fold(root.clone(), |path, part| path.join(part))
                            .display()
                    )
                })
                .collect();
            format!("&[\n{entries}]\n")
        };
        assert_eq!(
            table,
            table_of(test_case.expected_routes),
            "{}",
            test_case.description
        );
    }
    Ok(())
}
