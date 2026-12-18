//! Files dragged from File Explorer onto the bar (or its wake strip at the screen
//! edge) go onto the File Shelf. A standard OLE drop target: Windows shows the copy
//! cursor while files hover over the bar.

use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::POINTL;
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, ReleaseStgMedium, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

const CF_HDROP: u16 = 15;

fn file_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn has_files(data: &IDataObject) -> bool {
    unsafe { data.QueryGetData(&file_format()).is_ok() }
}

fn files(data: &IDataObject) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let Ok(mut medium) = data.GetData(&file_format()) else { return out };
        let hdrop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        for i in 0..count {
            let mut buf = [0u16; 1024];
            let len = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
            if len > 0 {
                out.push(String::from_utf16_lossy(&buf[..len]));
            }
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}

#[implement(IDropTarget)]
pub struct DropTarget {
    accepts: std::cell::Cell<bool>,
}

impl DropTarget {
    pub fn new() -> Self {
        Self { accepts: std::cell::Cell::new(false) }
    }
}

fn set_effect(effect: *mut DROPEFFECT, value: DROPEFFECT) {
    if !effect.is_null() {
        unsafe { *effect = value };
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ok = data.as_ref().is_some_and(has_files);
        self.accepts.set(ok);
        set_effect(effect, if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE });
        if ok {
            super::with_bar(|bar| bar.drag_enter());
        }
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        set_effect(effect, if self.accepts.get() { DROPEFFECT_COPY } else { DROPEFFECT_NONE });
        if self.accepts.get() {
            let (x, y) = (pt.x, pt.y);
            super::with_bar(|bar| bar.drag_over(x, y));
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if self.accepts.replace(false) {
            super::with_bar(|bar| bar.drag_leave());
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let paths = data.as_ref().map(files).unwrap_or_default();
        self.accepts.set(false);
        set_effect(effect, if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY });
        super::with_bar(|bar| bar.drag_drop(paths));
        Ok(())
    }
}

pub fn into_target(target: DropTarget) -> IDropTarget {
    target.into()
}
