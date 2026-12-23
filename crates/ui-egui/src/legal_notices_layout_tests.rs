// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Expanded legal notices must leave both ways of closing About on the screen.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use crate::{MailApp, Services};

#[test]
fn expanded_legal_notices_fit_the_desktop_minimum_window() {
    let now = 1_791_993_600;
    for theme in ["light", "dark"] {
        let session = mailcraft_engine::Session::at(mailcraft_engine::sample::mailbox(now, 0), now, 0);
        let mut app = MailApp::new(session, Services::default());
        app.autosave = false;
        app.session.driver.set_auto_sync(false);
        app.execute("ui.theme", json!({"value": theme})).unwrap();
        app.execute("ui.dialog", json!({"name": "legal"})).unwrap();
        let mut window = egui_kittest::Harness::builder()
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .with_size(egui::vec2(760.0, 480.0))
            .build_ui_state(
                |ui, app: &mut MailApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                app,
            );
        window.run_steps(4);
        window.get_by_label("Copyright and third-party notices").click();
        window.run_steps(4);

        let screen = window.ctx.content_rect();
        let dialog = window.get_by_role_and_label(Role::Window, "About Real Mail");
        assert!(screen.contains_rect(dialog.rect()), "{theme}: dialog {:?} outside {screen:?}", dialog.rect());
        let title_close = dialog.get_by_role_and_label(Role::Button, "Close window").rect();
        assert!(screen.contains_rect(title_close), "{theme}: title close button {title_close:?}");
        let footer_close = dialog.get_by_role_and_label(Role::Button, "Close").rect();
        assert!(screen.contains_rect(footer_close), "{theme}: footer close button {footer_close:?}");
    }
}
