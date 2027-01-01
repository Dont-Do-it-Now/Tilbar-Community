// SPDX-License-Identifier: GPL-3.0-only

//! Minimal runnable community widget template.

wit_bindgen::generate!({ world: "extension", path: "../../sdk/wit" });

struct Example;

impl Guest for Example {
    fn render(_widget: String) -> Vec<Node> {
        vec![Node {
            kind: NodeKind::Text("Example widget".into()),
            children: Vec::new(),
        }]
    }

    fn activate(_: String, _: String) {}
    fn fetched(_: u32, _: Result<Response, String>) {}
    fn settings_changed() {}
    fn answer(_: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_: String) {}
    fn shortcut(_: String) {}
}

export!(Example);
