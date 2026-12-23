//! With the `ui` feature, embed the built web UI (`ui/app/build`, or `DAGNET_UI_DIST`) for `dgn server`.

use std::process::ExitCode;

use dagnet_ui_assets::embedding::main::embed_ui::embed_ui;
use dagnet_ui_assets::embedding::models::UiBuild;

fn main() -> ExitCode {
    let build = UiBuild {
        server: "dgn server",
        dist: "../../ui/app/build",
        dist_variable: "DAGNET_UI_DIST",
        required_variable: "DAGNET_UI_REQUIRED",
        build_hint: "run `npm ci && npm run build` in ui/",
    };
    match embed_ui(&build) {
        Ok(directives) => {
            for directive in directives {
                println!("{directive}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
