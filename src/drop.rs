//! Soltar archivos sobre la papelera del dock. Todo se delega en la papelera de Windows: ella decide qué
//! acepta, mueve los archivos y avisa si algo no se puede recuperar.
use crate::app::Event;
use std::cell::{Cell, RefCell};
use windows::core::{implement, Ref, Result, HSTRING};
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::{CoCreateInstance, IBindCtx, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{BHID_SFUIObject, CLSID_DragDropHelper, IDropTargetHelper, IShellItem, SHCreateItemFromParsingName};

thread_local! {
    /// De dónde a dónde llega la papelera, en píxeles de pantalla; None si no está a la vista.
    static TRASH: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

pub fn set_trash(x: Option<(i32, i32)>) {
    TRASH.set(x);
}

fn windows_bin() -> Result<IDropTarget> {
    unsafe {
        let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(crate::windows_list::TRASH), None::<&IBindCtx>)?;
        i.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)
    }
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    /// Dibuja la miniatura de lo que se arrastra.
    image: Option<IDropTargetHelper>,
    data: RefCell<Option<IDataObject>>,
    /// La papelera de Windows, mientras el cursor está encima.
    bin: RefCell<Option<IDropTarget>>,
}

impl Target_Impl {
    /// Lo que pasaría al soltar en `pt`. `effect` trae lo que permite el origen.
    fn over(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) {
        crate::push(Event::Files(true));
        let on = TRASH.get().is_some_and(|(l, r)| (l..r).contains(&pt.x));
        let mut bin = self.bin.borrow_mut();
        unsafe {
            let done = match (&*bin, on) {
                (Some(b), true) => b.DragOver(keys, *pt, effect),
                (None, true) => windows_bin().and_then(|b| {
                    b.DragEnter(self.data.borrow().as_ref(), keys, *pt, effect)?;
                    *bin = Some(b);
                    Ok(())
                }),
                (_, false) => {
                    if let Some(b) = bin.take() {
                        let _ = b.DragLeave();
                    }
                    *effect = DROPEFFECT_NONE;
                    Ok(())
                }
            };
            if done.is_err() {
                *effect = DROPEFFECT_NONE;
            }
        }
    }

    fn end(&self) {
        *self.bin.borrow_mut() = None;
        *self.data.borrow_mut() = None;
        crate::push(Event::Files(false));
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        *self.data.borrow_mut() = data.cloned();
        self.over(keys, pt, effect);
        if let Some(i) = &self.image {
            let _ = unsafe { i.DragEnter(self.hwnd, data.as_ref(), &POINT { x: pt.x, y: pt.y }, *effect) };
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.over(keys, pt, effect);
        if let Some(i) = &self.image {
            let _ = unsafe { i.DragOver(&POINT { x: pt.x, y: pt.y }, *effect) };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if let Some(b) = self.bin.borrow_mut().take() {
            let _ = unsafe { b.DragLeave() };
        }
        if let Some(i) = &self.image {
            let _ = unsafe { i.DragLeave() };
        }
        self.end();
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let allowed = unsafe { *effect };
        self.over(keys, pt, effect);
        if let Some(i) = &self.image {
            let _ = unsafe { i.Drop(data.as_ref(), &POINT { x: pt.x, y: pt.y }, *effect) };
        }
        let bin = self.bin.borrow_mut().take();
        let mut done = Ok(());
        if let Some(b) = bin {
            unsafe {
                *effect = allowed;
                // El efecto que deja la papelera le dice al origen si le toca hacer algo más: no se cambia.
                done = b.Drop(data.as_ref(), keys, *pt, effect);
                if done.is_err() {
                    *effect = DROPEFFECT_NONE;
                }
            }
        }
        self.end();
        done
    }
}

pub fn register(hwnd: HWND) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        let image = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target { hwnd, image, data: Default::default(), bin: Default::default() }.into();
        RegisterDragDrop(hwnd, &t)
    }
}
