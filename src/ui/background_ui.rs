//! Sidebar background editing without holding application state across a modal loop.
use super::*;
pub(super) unsafe fn edit(ptr: *const RefCell<App>, owner: HWND) {
    let property = windows_sys::core::w!("StageManager.BackgroundEditorOpen");
    if !GetPropW(owner, property).is_null() {
        return;
    }
    let (current, swatches) = {
        let Ok(mut app) = (*ptr).try_borrow_mut() else {
            return;
        };
        app.cancel_peek();
        app.reveal_panel();
        (
            app.visuals.sidebar_background(),
            app.background_swatches.clone(),
        )
    };
    SetPropW(
        owner,
        windows_sys::core::w!("StageManager.MenuOpen"),
        1usize as HANDLE,
    );
    SetPropW(owner, property, 1usize as HANDLE);
    let result = crate::color_picker::show(owner, current, swatches);
    RemovePropW(owner, property);
    RemovePropW(owner, windows_sys::core::w!("StageManager.MenuOpen"));
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.auto_hide.hold_open();
        match result {
            Ok(Some(answer)) => {
                app.background = Some(answer.background);
                app.background_swatches = answer.swatches;
                app.visuals.set_sidebar_background(app.background);
                app.save_preferences();
                app.layout();
            }
            Ok(None) => {}
            Err(e) => app.show_error(e),
        }
    }
}
