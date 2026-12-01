use std::fs;

use park_platform::Size;

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("simpark-fd-{tag}-{}", std::process::id()));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn open_mode_selects_scrolls_and_double_clicks() {
    let dir = temp_dir("open");
    for i in 0..15 {
        fs::write(dir.join(format!("park_{i:02}.spk")), b"spk").unwrap();
    }
    fs::write(dir.join("legacy.prk"), b"FFIM").unwrap();
    let fonts = Fonts::new();
    let screen = Rect::new(0, 0, 640, 480);
    let mut dlg = FileDialog::open(dir);
    assert_eq!(dlg.entries().len(), 16);
    assert_eq!(dlg.selected(), Some(0));
    let lay = dlg.layout(screen);
    // Click down arrow to scroll.
    assert_eq!(
        dlg.input(Input::Press(lay.down.x + 5, lay.down.y + 5), screen, &fonts, 100),
        FileAction::Pending
    );
    assert_eq!(dlg.scroll, 1);
    // Mouse wheel scrolls down and back up.
    assert_eq!(dlg.input(Input::Wheel(3), screen, &fonts, 150), FileAction::Pending);
    assert_eq!(dlg.scroll, 4);
    assert_eq!(dlg.input(Input::Wheel(-3), screen, &fonts, 160), FileAction::Pending);
    assert_eq!(dlg.scroll, 1);
    // Click row 0 (which is entry 1), then double-click it to open.
    let r0 = (lay.rows_area.x + 10, lay.rows_area.y + 5);
    assert_eq!(dlg.input(Input::Press(r0.0, r0.1), screen, &fonts, 200), FileAction::Pending);
    assert_eq!(dlg.selected(), Some(1));
    let confirmed = dlg.input(Input::Press(r0.0, r0.1), screen, &fonts, 400);
    assert_eq!(confirmed, FileAction::Confirm(dlg.entries()[1].path.clone()));
    // Escape cancels.
    assert_eq!(dlg.input(Input::Char(ESCAPE), screen, &fonts, 500), FileAction::Cancel);
}

#[test]
fn save_mode_edits_filename_and_confirms_overwrite() {
    let dir = temp_dir("save");
    let existing = dir.join("Existing.spk");
    fs::write(&existing, b"old").unwrap();
    let fonts = Fonts::new();
    let screen = Rect::new(0, 0, 960, 540);
    let mut dlg = FileDialog::save(dir.clone(), "New Park");
    assert_eq!(dlg.filename(), "New Park.spk");
    // Confirming a new file succeeds immediately.
    assert_eq!(
        dlg.input(Input::Char('\r'), screen, &fonts, 100),
        FileAction::Confirm(dir.join("New Park.spk"))
    );
    // Clicking an existing entry fills filename; Enter prompts overwrite confirmation.
    let lay = dlg.layout(screen);
    dlg.input(Input::Press(lay.rows_area.x + 10, lay.rows_area.y + 5), screen, &fonts, 200);
    assert_eq!(dlg.filename(), "Existing.spk");
    assert_eq!(dlg.input(Input::Char('\r'), screen, &fonts, 300), FileAction::Pending);
    assert!(dlg.awaiting_overwrite());
    // Answering 'n' stays in the dialog.
    assert_eq!(dlg.input(Input::Char('n'), screen, &fonts, 400), FileAction::Pending);
    assert!(!dlg.awaiting_overwrite());
    // Trying again and answering 'y' confirms overwrite.
    assert_eq!(dlg.input(Input::Char('\r'), screen, &fonts, 500), FileAction::Pending);
    assert_eq!(dlg.input(Input::Char('y'), screen, &fonts, 600), FileAction::Confirm(existing));
    // Drawing works cleanly at 960 × 540.
    let mut fb = Framebuffer::new(Size::new(960, 540));
    dlg.draw(&mut fb, &fonts);
    assert!(fb.pixels().iter().any(|&p| p != 0));
}
